"""Synthetic planner controls. This is not a compiler or conversion test."""
from copy import deepcopy
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
import plan_link_capture as p


def h(x): return p.sha(str(x).encode())


class CapturePlanTests(unittest.TestCase):
    def setUp(self):
        self.tmp = TemporaryDirectory()
        base = Path(self.tmp.name).resolve()
        self.run = base / "actual"
        self.stock = base / "pinned"
        self.run.mkdir(); self.stock.mkdir()
        self.files = {}
        for f in ("src/main.blood", "src/a.blood", "src/b.blood", "std/c.blood"):
            for r in (self.run, self.stock):
                x = r / f
                x.parent.mkdir(exist_ok=True)
                x.write_bytes((f + "\n").encode())
            self.files[f] = p.sha((self.run / f).read_bytes())
        def row(i, f, *, selected=False, origin="local", spec=None):
            return {"row_index":i, "id_hi":7, "id_lo":i+11, "unit_id":h(i),
                    "specialization":spec, "link_unit_kind":"symbol",
                    "link_unit_hash":h(i+100), "selected_source_def":selected,
                    "source_pkg":"app", "source_ns":"", "source_label":"d"+str(i),
                    "source_file":f, "source_origin":origin, "owner":"app",
                    "calls_sha256":h(999)}
        rows = [row(0,"src/main.blood",selected=True),
                row(1,str(self.run/"src/a.blood")), row(2,"src/b.blood",spec=h(48)),
                row(3,"std/c.blood"), row(4,None,origin=None),
                row(5,"/not/this/run/src/a.blood"),
                row(6,"src/b.blood",origin="mounted")]
        obs = p.identity(rows[0]) | {"file":"src/main.blood","status":"checked_plain",
                                    "reason":"checked_plain"}
        self.report = {"schema":1,"compiler_sha":p.PIN,"proof_scope":"closed_instance_query",
                       "entry":"app.main","entry_hi":7,"entry_lo":11,"target":"test-target",
                       "source_files":[{"file":"src/main.blood","sha256":self.files["src/main.blood"]}],
                       "instances":[obs],"link_products":rows}
        self.gate = {"schema":p.FULL_GATE,"scope":"full",
                     "source":{"reviewed_candidate_patch_sha256":h(40)},
                     "actual":{"stdout_sha256":h(1),"workspace_sha256":h(2),
                               "actual_clean_static_compiler_exit":True},
                     "build":{"actual_build_exit_zero":True,"actual_check_diagnostics_zero":True},
                     "host_executed":False,"native_linked":False,"complete_application_conversion_claim":False,
                     "data_gate":{"inventory":{"actual_link_inventory_rows":len(rows),
                          "distinct_actual_link_products":len(rows),"all_ready_calls_packed_sha_recomputed":True},
                          "rows":[p.identity(obs) | {"producer_status":"checked_plain",
                                   "reason":"checked_plain","independent_plain_proof":{"synthetic":True}}],
                          "checked_instance_independent_count":0,"checked_plain_independent_count":1}}
        self.projection = {"compiler_pin":p.PIN,"entry":"app.main","workspace_sha256":h(2),
                           "source_revision":h(3),"host_executed":False,"native_linked":False,
                           "static_query_executed":False,"frozen_source_files":self.files,
                           "files":["src/main.blood"]}
    def tearDown(self):
        self.tmp.cleanup()
    def run_plan(self, *, files=2, products=2, size=100000, **options):
        return p.plan(self.report,self.gate,self.projection,self.run,self.stock,files,products,size,
                      report_sha=h(1),receipt_sha=h(9),projection_sha=h(10),**options)
    def test_exact_partition_and_order(self):
        d=self.run_plan()
        self.assertEqual(d["counts"],{"selected_independently_checked":1,
                          "selected_still_blocked":0,"additional_local_products":3,
                          "outside_local_capture_products":3})
        self.assertEqual([[x["file"] for x in b["selection"]] for b in d["batches"]],
                         [["src/a.blood","src/b.blood"],["std/c.blood"]])
        self.assertFalse(d["application_conversion_claim"])
    def test_no_guess_basename_or_mounted(self):
        d=self.run_plan()
        m=d["blocked_or_unlocated_products"]
        self.assertEqual(set(m),{"mounted_compiler_source","no_compiler_source_site",
                                  "local_source_outside_exact_run"})
    def test_oversize_kept(self):
        d=self.run_plan(size=1)
        self.assertEqual(len(d["batches"]),3)
        self.assertTrue(all(x["exceeds_requested_limit"] for x in d["batches"]))
    def test_source_changed(self):
        (self.run/"src/a.blood").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError,"source bytes differ"):self.run_plan()
    def test_frozen_source_changed(self):
        (self.stock/"src/a.blood").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError,"source bytes differ"):self.run_plan()
    def test_bad_receipt(self):
        self.gate["actual"]["stdout_sha256"]=h(9999)
        with self.assertRaisesRegex(ValueError,"receipt"):self.run_plan()
    def test_unknown_reachability_never_accepted(self):
        self.gate["data_gate"]["rows"][0]["independent_plain_proof"]=None
        self.gate["data_gate"]["checked_plain_independent_count"]=0
        d=self.run_plan()
        self.assertEqual(d["counts"]["selected_still_blocked"],1)
        self.assertIn("existing_capture_proof_blocker",d["blocked_or_unlocated_products"])
    def test_identity_duplicate(self):
        repeated=deepcopy(self.report["link_products"][1]);repeated["row_index"]=7
        self.report["link_products"].append(repeated)
        self.gate["data_gate"]["inventory"]["actual_link_inventory_rows"]=8
        self.assertEqual(self.run_plan()["total_distinct_actual_link_products"],7)
    def test_contradictory_duplicate(self):
        repeated=deepcopy(self.report["link_products"][1]);repeated["row_index"]=7;repeated["owner"]="other"
        self.report["link_products"].append(repeated)
        self.gate["data_gate"]["inventory"]["actual_link_inventory_rows"]=8
        with self.assertRaisesRegex(ValueError,"contradictory duplicate"):self.run_plan()
    def test_different_owner_site_retained(self):
        self.report["link_products"][0]["source_file"]="src/a.blood"
        self.assertEqual(len(self.run_plan()["selected_source_site_disagreements"]),1)
    def test_already_selected_site_different_def(self):
        self.report["link_products"][1]["source_file"]="src/main.blood"
        self.assertIn("unselected_product_at_existing_source_site",
                      self.run_plan()["blocked_or_unlocated_products"])
    def test_no_invented_source_alias(self):
        self.report["link_products"][1]["source_file"]="src/../src/a.blood"
        self.assertIn("unrecognized_local_source_path",
                      self.run_plan()["blocked_or_unlocated_products"])
    def test_symlink_refused(self):
        (self.run/"src/a.blood").unlink()
        (self.run/"src/a.blood").symlink_to(self.stock/"src/a.blood")
        with self.assertRaisesRegex(ValueError,"noncanonical input"):self.run_plan()
    def test_duplicate_json(self):
        with self.assertRaisesRegex(ValueError,"duplicate JSON"):p.decode(b'{"x":1,"x":2}')
    def test_old_report_inventory_absent(self):
        del self.report["link_products"]
        with self.assertRaises(KeyError):self.run_plan()
    def test_bad_selection(self):
        self.projection["files"]=["src/a.blood"]
        with self.assertRaisesRegex(ValueError,"selected source mismatch"):self.run_plan()
    def test_derived_projection_exact_selection(self):
        d=self.run_plan()
        origin=deepcopy(self.projection)
        n=p.projection_for_batch(d,self.projection,0,plan_sha=h(91),projection_sha=h(10))
        self.assertEqual(n["files"],["src/a.blood","src/b.blood"])
        self.assertEqual(n["target"],"link-capture-1")
        self.assertEqual(n["frozen_source_files"],origin["frozen_source_files"])
        self.assertEqual(self.projection,origin)
    def test_derived_projection_refuses_oversize(self):
        d=self.run_plan(size=1)
        with self.assertRaisesRegex(ValueError,"exceeds reviewed bounds"):
            p.projection_for_batch(d,self.projection,0,plan_sha=h(91),projection_sha=h(10))
    def test_derived_projection_refuses_mutated_hash(self):
        d=self.run_plan();d["batches"][0]["selection"][0]["sha256"]=h(99)
        with self.assertRaisesRegex(ValueError,"source mismatch"):
            p.projection_for_batch(d,self.projection,0,plan_sha=h(91),projection_sha=h(10))
    def test_derived_projection_refuses_wrong_parent(self):
        d=self.run_plan()
        with self.assertRaisesRegex(ValueError,"projection differ"):
            p.projection_for_batch(d,self.projection,0,plan_sha=h(91),projection_sha=h(11))
    def test_exact_locked_provider_retained_outside_capture(self):
        root=Path(self.tmp.name).resolve();cache=root/"run-cache";frozen=root/"frozen-cache"
        for pth in (cache,frozen):
            (pth/"abc").mkdir(parents=True)
            (pth/"abc/live.blood").write_bytes(b"original locked bytes")
        self.report["link_products"][5]["source_file"]=".blood/pkgs/abc/live.blood"
        self.projection["frozen_cache_files"]={"abc/live.blood":p.sha(b"original locked bytes")}
        d=self.run_plan(run_cache_root=cache,frozen_cache_root=frozen)
        self.assertEqual(d["counts"]["additional_local_products"],3)
        self.assertEqual(d["exact_locked_provider_sources"]["abc/live.blood"]["sha256"],
                         self.projection["frozen_cache_files"]["abc/live.blood"])
        self.assertIn("exact_locked_provider_source_not_projected",d["blocked_or_unlocated_products"])
        (cache/"abc/live.blood").write_bytes(b"wrong")
        with self.assertRaisesRegex(ValueError,"locked provider source bytes differ"):
            self.run_plan(run_cache_root=cache,frozen_cache_root=frozen)
    def test_prioritize_actual_static_entry_distance(self):
        self.report["target"]="x86_64-unknown-linux-gnu"
        rows=self.report["link_products"]
        for r in rows:r.update({"calls_status":"ready","calls":[]})
        rows[0]["calls"]=[p.identity(rows[3])|{"target_mask":1},
                          p.identity(rows[1])|{"target_mask":2}]
        rows[3]["calls"]=[p.identity(rows[2])|{"target_mask":255}]
        d=self.run_plan(prioritize_entry=True)
        self.assertEqual(d["ordering"]["entry_call_distances_observed"],3)
        self.assertEqual(d["ordering"]["unmatched_live_call_targets"],0)
        self.assertEqual([x["file"] for x in d["batches"][0]["selection"]],
                         ["std/c.blood","src/b.blood"])
        self.assertEqual(d["counts"]["additional_local_products"],3)


if __name__ == "__main__":
    unittest.main()
