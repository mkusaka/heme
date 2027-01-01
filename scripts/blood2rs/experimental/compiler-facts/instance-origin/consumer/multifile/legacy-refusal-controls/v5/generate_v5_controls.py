#!/usr/bin/env python3
"""Reproduce the historical 16 CLI_USAGE fact mutations; never edit original evidence."""
import argparse
import copy
import gzip
import hashlib
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
FIXTURES = HERE.parent / "fixtures"
EXPECTED = HERE / "historical-expected.json"
PINS = HERE / "source-pins.json"
OWNER = "switchblade.CLI_USAGE"
ORIGINAL_FACTS = "e71a6060271c112c760615efb3006e7314d0ea3ace9a59a0ab3fad5195a4d566"
ORIGINAL_SURFACE = "11c0369fdc2f0a7bc10f0a8fffcfc2a554a034b190b47fb1b7039c29619caee3"
ORIGINAL_SOURCE = "148c39a3d3e96c2e3b78d7db1fe5c3a30396cd7a2ab98d9598f574ac04846096"
WORKSPACE = "913dcb55782987d8e1cbff91fbcaffc08ad74278b19132eeb3770b427a60128e"
TAGS = ("typed_literal_differs", "both_literals_diff_source", "missing_checked_text",
        "duplicate_checked_text", "wrong_expr_id", "wrong_access_complete",
        "wrong_access_identity", "wrong_access_defid", "wrong_access_kind",
        "duplicate_access", "missing_access", "duplicate_checked_body",
        "wrong_checked_decl_ops", "wrong_contract_defid", "no_checked_empty_ownership",
        "checked_place_graph_incomplete")


def need(ok, reason):
    if not ok:
        raise ValueError(reason)


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def file_sha(path):
    need(path.is_file() and not path.is_symlink(), "expected a regular file")
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def load(path):
    return json.loads(path.read_bytes())


def encode(value):
    # Exact historical mutation serialization, not the compact original report format.
    return (json.dumps(value, sort_keys=True, indent=2, ensure_ascii=False) + "\n").encode("utf-8")


def read_fixture(directory, filename, expected_hash, expected_size):
    prov = load(directory / "cli_args.provenance.json")
    pin = prov["gzip"][filename]
    path = directory / filename
    need(pin["uncompressed_sha256"] == expected_hash and pin["uncompressed_bytes"] == expected_size,
         "fixture uncompressed pin")
    need(path.stat().st_size == pin["compressed_bytes"] and file_sha(path) == pin["compressed_sha256"],
         "fixture compressed pin")
    with gzip.open(path, "rb") as stream:
        raw = stream.read(expected_size + 1)
        need(len(raw) == expected_size and not stream.read(1), "fixture decoded extent")
    need(digest(raw) == expected_hash, "fixture decoded hash")
    return raw


def original_inputs(directory=FIXTURES):
    raw = read_fixture(directory, "cli_args.facts.json.gz", ORIGINAL_FACTS, 3250289)
    syntax = read_fixture(directory, "cli_args.syntax.json.gz", ORIGINAL_SURFACE, 400594)
    facts = json.loads(raw)
    surface = json.loads(syntax)
    need(facts["version"] == 1 and facts["schema"] == 2 and
         facts["source_file"] == surface["file"] == "src/cli_args.blood" and
         facts["source_sha256"] == surface["source_sha256"] == ORIGINAL_SOURCE and
         facts["workspace_sha256"] == WORKSPACE and facts["compiler_sha"] ==
         "c3b7430d145ebedb7248e0b92a86780d14c8c211", "original report identity")
    return raw, syntax, facts


def index(facts, field, phase=None):
    rows = [i for i, x in enumerate(facts[field]) if x["caller"] == OWNER and
            (phase is None or x.get("phase") == phase)]
    need(len(rows) == 1, f"exact one {field}/{phase} owner")
    return rows[0]


def mutate(facts, tag):
    need(tag in TAGS, "unknown mutation")
    idx = [i for i, x in enumerate(facts["expressions"]) if x["caller"] == OWNER and x["kind"] == "text"]
    need(len(idx) == 2 and {facts["expressions"][i]["phase"] for i in idx} == {"typed", "checked"},
         "exact two original text rows")
    ity = next(i for i in idx if facts["expressions"][i]["phase"] == "typed")
    ich = next(i for i in idx if facts["expressions"][i]["phase"] == "checked")
    ia = index(facts, "access_body_kinds")
    ib = index(facts, "checked_bodies")
    ig = index(facts, "place_graphs", "checked")
    ic = index(facts, "contracts")
    idecl = index(facts, "declarations", "checked")
    actual = facts["access_body_kinds"][ia]
    need(actual["facts_complete"] is True and actual["identity_match"] is True and
         (actual["id_hi"], actual["id_lo"]) == (7, 2286), "exact original AccessUnit")
    f = copy.deepcopy(facts)
    if tag == "typed_literal_differs":
        f["expressions"][ity]["literal_text"] = "X" + f["expressions"][ity]["literal_text"]
    elif tag == "both_literals_diff_source":
        for i in idx:
            f["expressions"][i]["literal_text"] = "X" + f["expressions"][i]["literal_text"]
    elif tag == "missing_checked_text": f["expressions"].pop(ich)
    elif tag == "duplicate_checked_text": f["expressions"].append(copy.deepcopy(f["expressions"][ich]))
    elif tag == "wrong_expr_id": f["expressions"][ich]["expr_id"] = 1
    elif tag == "wrong_access_complete": f["access_body_kinds"][ia]["facts_complete"] = False
    elif tag == "wrong_access_identity": f["access_body_kinds"][ia]["identity_match"] = False
    elif tag == "wrong_access_defid": f["access_body_kinds"][ia]["id_lo"] += 1
    elif tag == "wrong_access_kind": f["access_body_kinds"][ia]["kind"] = "solved_header"
    elif tag == "duplicate_access": f["access_body_kinds"].append(copy.deepcopy(f["access_body_kinds"][ia]))
    elif tag == "missing_access": f["access_body_kinds"].pop(ia)
    elif tag == "duplicate_checked_body": f["checked_bodies"].append(copy.deepcopy(f["checked_bodies"][ib]))
    elif tag == "wrong_checked_decl_ops": f["declarations"][idecl]["op_count"] = 2
    elif tag == "wrong_contract_defid": f["contracts"][ic]["id_lo"] += 1
    elif tag == "no_checked_empty_ownership": f["checked_bodies"].pop(ib)
    elif tag == "checked_place_graph_incomplete": f["place_graphs"][ig]["facts_complete"] = False
    return encode(f)


def verify_controls(directory=FIXTURES):
    raw, syntax, facts = original_inputs(directory)
    history = load(EXPECTED)
    need(history["original_facts_sha256"] == ORIGINAL_FACTS and history["original_syntax_sha256"] == ORIGINAL_SURFACE and
         history["original_source_sha256"] == ORIGINAL_SOURCE and history["root"] == OWNER, "historical scope")
    rows = history["historical_corrected_v5_r2_controls"]
    need(tuple(r["case"] for r in rows) == TAGS, "historical case order")
    for r in rows:
        data = mutate(facts, r["case"])
        need(len(data) == r["mutated_facts_bytes"] and digest(data) == r["mutated_facts_sha256"],
             f"historical mutation byte mismatch: {r['case']}")
        need(r["historical_no_rust"] is True and r["historical_actual_exit_code"] in (1, 2), "historical refusal")
    bad = next(r for r in rows if r["case"] == "wrong_access_complete")
    old = history["historical_original_v5_bad_control"]
    need(old["mutated_facts_sha256"] == bad["mutated_facts_sha256"] and old["observed_exit_code"] == 0 and
         old["observed_generated_rust_sha256"] == history["positive_generated_rust_sha256"], "historical false accept")
    need(digest(raw) == ORIGINAL_FACTS, "unchanged original")
    return raw, syntax, facts, history


def manifest(workspace, source, facts, syntax):
    prov = load(FIXTURES / "cli_args.provenance.json")
    return {"version": 1, "exporter_sha256": prov["semantic_exporter_sha256"],
            "semantic_exporter_sha256": prov["semantic_exporter_sha256"],
            "syntax_exporter_sha256": prov["syntax_exporter_sha256"], "workspace_root": str(workspace),
            "workspace_sha256": WORKSPACE, "files": [{"relative": "src/cli_args.blood", "source": str(source),
            "facts": str(facts), "facts_sha256": file_sha(facts), "syntax": str(syntax), "syntax_sha256": ORIGINAL_SURFACE}]}


def write_new(path, data):
    with path.open("xb") as stream:
        stream.write(data)


def prepare(workspace, out, directory=FIXTURES, tags=TAGS):
    raw, syntax, facts, history = verify_controls(directory)
    workspace = workspace.resolve(strict=True)
    source = workspace / "src/cli_args.blood"
    need(file_sha(source) == ORIGINAL_SOURCE, "exact original source required")
    out = out.absolute()
    need(not out.exists() and not out.is_relative_to(workspace), "fresh output outside source tree required")
    out.mkdir(mode=0o700)
    base = out / "original"; base.mkdir()
    fp, sp = base / "facts.json", base / "syntax.json"
    write_new(fp, raw); write_new(sp, syntax)
    write_new(base / "manifest.json", encode(manifest(workspace, source, fp, sp)))
    for tag in tags:
        d = out / tag; d.mkdir()
        fp = d / "mutated-facts.json"
        write_new(fp, mutate(facts, tag))
        write_new(d / "manifest.json", encode(manifest(workspace, source, fp, sp)))
    need(file_sha(source) == ORIGINAL_SOURCE, "source unchanged")
    write_new(out / "preparation.json", encode({"exact_historical_mutation_bytes_verified": True,
        "prepared_tags": list(tags), "original_facts_sha256": ORIGINAL_FACTS,
        "native_executed": False, "workspace_digest_requires_actual_native_manifest_gate": WORKSPACE}))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--fixtures", type=Path, default=FIXTURES)
    sub = p.add_subparsers(dest="mode", required=True)
    sub.add_parser("verify-data", help="verify exact historical fixture and all 16 mutations (no native run)")
    q = sub.add_parser("prepare", help="materialize fresh path-rebased manifests and exact mutations")
    q.add_argument("--workspace", type=Path, required=True)
    q.add_argument("--out", type=Path, required=True)
    q.add_argument("--case", action="append", choices=TAGS)
    a = p.parse_args()
    if a.mode == "verify-data":
        verify_controls(a.fixtures)
        print("verified exact original facts/Surface and all 16 historical mutation bytes; no native execution")
    else:
        tags = tuple(a.case) if a.case else TAGS
        need(len(set(tags)) == len(tags), "duplicate requested case")
        prepare(a.workspace, a.out, a.fixtures, tags)
        print("prepared fresh exact mutations; no native execution")


if __name__ == "__main__":
    main()
