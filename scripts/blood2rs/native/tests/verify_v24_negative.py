#!/usr/bin/env python3
"""Adversarial *local fixture* checks for native v24 checked lowering.

These intentionally change one serialized compiler observation and recompute
its transport digest. They are negative tests against the emitter boundary,
not new compiler facts. Source bytes/workspace remain the exact real checked
fixture. The normal target wrapper additionally verifies trusted producers.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

def digest(data):
    return hashlib.sha256(data).hexdigest()

def one(doc, **criteria):
    rows = [row for row in doc["expressions"]
            if all(row.get(key) == value for key, value in criteria.items())]
    assert len(rows) == 1, (criteria, len(rows))
    return rows[0]

def write(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, sort_keys=True) + "\n")

def cases(suite):
    if suite == "color":
        def capture(doc):
            row = one(doc, caller="switchblade.find_byte_at", phase="checked", kind="closure")
            row["args"][0]["local"] = 0
        def link(doc):
            row = one(doc, caller="switchblade.find_byte_at", phase="checked",
                      kind="call", callee="std.text.find_byte_from")
            row["args"][2]["temp"] += 100000
        def failures(doc):
            row = one(doc, caller="switchblade.parse_u64", phase="checked",
                      kind="call", callee="std.num.parse_u64")
            row["fails"] = ["std.Malformed"]
            return row["caller"]
        def show(doc):
            row = next(x for x in doc["expressions"]
                       if x.get("caller") == "switchblade.fmt_pad2" and
                       x.get("kind") == "call" and x.get("phase") == "checked" and
                       x.get("callee") == "std.Show.show")
            row["ty"] = "u64"
        def binder(doc):
            row = one(doc, caller="switchblade.color_alpha_text", phase="checked", kind="bind")
            row["target_local"] += 100000
        return [
            ("capture-local", "src/input/text.blood", "switchblade.find_byte_at", capture),
            ("callback-temp", "src/input/text.blood", "switchblade.find_byte_at", link),
            ("failure-set", "src/input/text.blood", None, failures),
            ("format-show", "src/input/text.blood", "switchblade.fmt_pad2", show),
            ("condition-binder", "src/calc/color_format.blood", "switchblade.color_alpha_text", binder),
        ]
    def capacity(doc):
        row = one(doc, caller="switchblade.tokenize_in", phase="checked",
                  kind="intrinsic", intrinsic="buf_grow_u8")
        row["args"][2]["temp"] += 100000
    def pop_failure(doc):
        row = one(doc, caller="switchblade.tokenize_in", phase="checked",
                  kind="call", callee="std.Vec.pop")
        row["fails"] = []
    def indexed_view(doc):
        row = one(doc, caller="switchblade.dt_parse_date_expr_anchored", phase="checked",
                  kind="call", callee="switchblade.dt_parse_year4", start=9841, end=9870)
        assert row["args"][0]["place"] is not None
        row["args"][0]["place"] = None
    def literal_guard(doc):
        row = one(doc, phase="checked", kind="text", literal_text="6 months",
                  caller="switchblade.arithmetic containing a YYYY-MM substring is not dropped as a date",
                  start=27941, end=28032)
        row["literal_text"] = "incorrect"
        return row["caller"]
    return [
        ("capacity-temp", "src/calc/calc_math.blood", "switchblade.tokenize_in", capacity),
        ("pop-failure", "src/calc/calc_math.blood", "switchblade.tokenize_in", pop_failure),
        ("indexed-view-place", "src/calc/datetime_calc.blood", "switchblade.dt_parse_date_expr_anchored", indexed_view),
        ("readonly-literal", "src/calc/calc_tests.blood", None, literal_guard),
    ]

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--manifest", type=Path, required=True)
    p.add_argument("--emitter", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--suite", choices=("color", "calc"), required=True)
    a = p.parse_args()
    a.out.mkdir()
    manifest = json.loads(a.manifest.read_text())
    expected = 108 if a.suite == "color" else 247
    baseline = a.out / "baseline.json"
    run = subprocess.run([str(a.emitter), "--audit", str(a.manifest), str(baseline)],
                         capture_output=True, text=True)
    assert run.returncode == 0, run.stderr
    base = json.loads(baseline.read_text())
    assert len(base["emitted"]) == expected and not base["diagnostics"] and base["emission_ok"]
    proof = []
    for name, relative, item, change in cases(a.suite):
        out = a.out / name
        out.mkdir()
        changed = json.loads(a.manifest.read_text())
        row = next(x for x in changed["files"] if x["relative"] == relative)
        original = Path(row["facts"]).read_bytes()
        assert digest(original) == row["facts_sha256"]
        facts = json.loads(original)
        dynamic_item = change(facts)
        item = item or dynamic_item
        mutant = out / "facts.json"
        write(mutant, facts)
        row["facts"] = str(mutant.resolve())
        row["facts_sha256"] = digest(mutant.read_bytes())
        assert row["facts_sha256"] != digest(original)
        wire = out / "manifest.json"
        write(wire, changed)
        audit = out / "audit.json"
        run = subprocess.run([str(a.emitter), "--audit", str(wire.resolve()), str(audit.resolve())],
                             capture_output=True, text=True)
        (out / "stderr").write_text(run.stderr)
        assert run.returncode == 1 and audit.is_file(), (name, run.returncode, run.stderr)
        result = json.loads(audit.read_text())
        reasons = [d["reason"] for d in result["diagnostics"] if d["item"] == item]
        assert reasons and item not in result["emitted"] and not result["emission_ok"], (name, item, result["diagnostics"])
        proof.append({"case": name, "item": item, "refusal": reasons, "facts_sha256": row["facts_sha256"]})
        print(name, "refused", "; ".join(reasons))
    write(a.out / "receipt.json", {"suite": a.suite, "baseline": expected,
          "emitter_sha256": digest(a.emitter.read_bytes()), "observations": proof})
    print(f"{len(proof)}/{len(proof)} deliberately corrupted compiler observations refused")

if __name__ == "__main__":
    main()
