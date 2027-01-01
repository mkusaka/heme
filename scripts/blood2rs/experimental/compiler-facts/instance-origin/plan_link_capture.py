#!/usr/bin/env python3
"""Plan another exact static capture from a verified full Link inventory.

This is an experimental, read-only planner. It neither invokes Blood nor
asserts that an inventory row can be lowered to Rust. It never resolves a
definition from a guessed basename or qualified-name suffix.
"""
from __future__ import annotations

import argparse
from collections import Counter, defaultdict, deque
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import stat

PIN = "c3b7430d145ebedb7248e0b92a86780d14c8c211"
FULL_GATE = "origin-proof-independent-actual-v1"
LOCAL_SOURCE = "exact_projected_local_source"


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def unique(pairs):
    obj = {}
    for name, value in pairs:
        require(name not in obj, "duplicate JSON member: " + name)
        obj[name] = value
    return obj


def decode(data):
    return json.loads(data, object_pairs_hook=unique,
                      parse_constant=lambda x: (_ for _ in ()).throw(ValueError(x)))


def sha(data):
    return hashlib.sha256(data).hexdigest()


def hash64(value):
    return type(value) is str and re.fullmatch("[0-9a-f]{64}", value) is not None


def canonical(path, is_dir=False):
    require(path.is_absolute() and path.resolve(strict=True) == path
            and not path.is_symlink(), "noncanonical input")
    mode = path.lstat().st_mode
    require(stat.S_ISDIR(mode) if is_dir else stat.S_ISREG(mode), "nonregular input")
    return path


def pinned(path, digest):
    require(hash64(digest), "explicit SHA256 pin required")
    data = canonical(path).read_bytes()
    require(sha(data) == digest, "input digest differs")
    return data


def product(row):
    hi, lo = row["id_hi"], row["id_lo"]
    require(type(hi) is int and type(lo) is int and 0 <= hi < 2**64
            and 0 <= lo < 2**64, "invalid definition identity")
    spec, unit = row["specialization"], row["unit_id"]
    require((spec is None or hash64(spec)) and hash64(unit), "invalid instance identity")
    return hi, lo, spec, unit


def identity(row):
    hi, lo, spec, unit = product(row)
    return {"id_hi": hi, "id_lo": lo, "specialization": spec, "unit_id": unit}


def source_relative(site, origin, run_root, source_map):
    if site is None and origin is None:
        return None, "no_compiler_source_site"
    require(type(site) is str and bool(site) and origin in ("local", "mounted"),
            "partial compiler source-site metadata")
    # A mounted module is not silently substituted by a source checkout.
    if origin == "mounted":
        return None, "mounted_compiler_source"
    if "\\" in site or "\x00" in site:
        return None, "unrecognized_local_source_path"
    if site.startswith("/"):
        prefix = str(run_root) + "/"
        if not site.startswith(prefix):
            return None, "local_source_outside_exact_run"
        site = site[len(prefix):]
    rel = PurePosixPath(site)
    if (rel.as_posix() != site or rel.is_absolute()
            or not rel.parts or any(p in ("", ".", "..") for p in rel.parts)
            or not site.endswith(".blood") or site not in source_map):
        return None, "unrecognized_local_source_path"
    return site, LOCAL_SOURCE


def entry_call_distances(report):
    """Rank, but never omit, products by exact static Linux call distance.

    The pinned compiler query/close.blood close_target_mask uses Linux bit 1.
    This is an ordering aid for the measured x86_64 Linux target, not a
    runtime reachability or platform-independent conversion claim.
    """
    require(report["target"]=="x86_64-unknown-linux-gnu", "entry ordering is Linux-target-only")
    inv={product(r):r for r in report["link_products"]}
    roots=[k for k in inv if k[:2]==(report["entry_hi"],report["entry_lo"]) and k[2] is None]
    require(len(roots)==1,"no unique actual plain-request entry product")
    distance={roots[0]:0};queue=deque(roots);unknown=set()
    while queue:
        k=queue.popleft();r=inv[k]
        require(r["calls_status"]=="ready" and type(r["calls"]) is list,
                "entry ordering requires actual ready Calls")
        for c in r["calls"]:
            mask=c["target_mask"];require(type(mask) is int and 0<=mask<=255,"invalid target mask")
            if not (mask & 1):continue
            child=product(c)
            if child not in inv:
                unknown.add(child);continue
            if child not in distance:
                distance[child]=distance[k]+1;queue.append(child)
    return distance,len(unknown)


def validate_binding(report, gate, projection, report_sha, projection_sha):
    require(report["schema"] == 1 and report["compiler_sha"] == PIN
            and report["proof_scope"] == "closed_instance_query", "wrong report")
    require(gate["schema"] == FULL_GATE and gate["scope"] == "full"
            and gate["actual"]["stdout_sha256"] == report_sha
            and gate["actual"]["actual_clean_static_compiler_exit"] is True
            and gate["source"]["reviewed_candidate_patch_sha256"]
            and gate["build"]["actual_build_exit_zero"] is True
            and gate["build"]["actual_check_diagnostics_zero"] is True
            and gate["host_executed"] is False and gate["native_linked"] is False
            and gate["complete_application_conversion_claim"] is False,
            "no matching independent actual full-report receipt")
    require(projection["compiler_pin"] == PIN
            and projection["entry"] == report["entry"]
            and gate["actual"]["workspace_sha256"] == projection["workspace_sha256"],
            "projection and actual run differ")
    require(projection["host_executed"] is False and projection["native_linked"] is False
            and projection["static_query_executed"] is False,
            "projection has unrelated execution claims")
    source_map = projection["frozen_source_files"]
    require(type(source_map) is dict and all(type(k) is str and hash64(v)
                                           for k, v in source_map.items()), "invalid source manifest")
    # Source selection order is part of the pinned report, not a glob inferred here.
    selected_files = [r["file"] for r in report["source_files"]]
    require(selected_files == projection["files"]
            and len(set(selected_files)) == len(selected_files), "selected source mismatch")
    for row in report["source_files"]:
        require(source_map.get(row["file"]) == row["sha256"], "selected source bytes differ")
    inv = gate["data_gate"]["inventory"]
    require(inv["actual_link_inventory_rows"] == len(report["link_products"])
            and inv["all_ready_calls_packed_sha_recomputed"] is True,
            "independent inventory receipt differs")
    return source_map, selected_files


def plan(report, gate, projection, run_root, verified_source_root, max_files, max_products,
         max_source_bytes, *, report_sha, receipt_sha, projection_sha,
         run_cache_root=None, frozen_cache_root=None, prioritize_entry=False):
    require(1 <= max_files <= 256 and 1 <= max_products <= 10000
            and 1 <= max_source_bytes <= 32 * 1024 * 1024, "unsupported batching limits")
    source_map, selected_files = validate_binding(report, gate, projection,
                                                 report_sha, projection_sha)
    root = canonical(verified_source_root, True)
    run_root = canonical(run_root, True)
    require((run_cache_root is None)==(frozen_cache_root is None),
            "provide both actual and frozen locked provider-cache roots")
    cache_map=projection.get("frozen_cache_files",{})
    if run_cache_root is not None:
        run_cache_root=canonical(run_cache_root,True)
        frozen_cache_root=canonical(frozen_cache_root,True)
        require(type(cache_map) is dict and all(type(k) is str and hash64(v)
                                                for k,v in cache_map.items()),"invalid provider-cache map")
    distance,unmatched=(entry_call_distances(report) if prioritize_entry else ({},None))
    observed = {product(r): r for r in report["instances"]}
    require(len(observed) == len(report["instances"]), "duplicate instance observation")
    independent = {product(r): r for r in gate["data_gate"]["rows"]}
    require(set(independent) == set(observed)
            and len(independent) == len(gate["data_gate"]["rows"]),
            "independent rows do not cover selected observations")
    by_product, file_products, missing = {}, defaultdict(list), defaultdict(list)
    checked_source = {}
    checked_locked_sources={}
    counts = Counter({"selected_independently_checked": 0,
                      "selected_still_blocked": 0,
                      "additional_local_products": 0,
                      "outside_local_capture_products": 0})
    selected_site_disagreements = []
    for i, row in enumerate(report["link_products"]):
        require(type(row["row_index"]) is int and row["row_index"] == i,
                "non-dense Link inventory")
        key = product(row)
        label = (row["source_pkg"], row["source_ns"], row["source_label"], row["owner"])
        require(all(type(p) is str for p in label), "invalid compiler binding label")
        require(type(row["selected_source_def"]) is bool, "bad selected membership")
        site, classification = source_relative(row["source_file"], row["source_origin"],
                                               run_root, source_map)
        locked_site=None
        raw_site=row["source_file"]
        if (site is None and row["source_origin"]=="local" and type(raw_site) is str
                and raw_site.startswith(".blood/pkgs/") and run_cache_root is not None):
            rel=raw_site[len(".blood/pkgs/"):]
            if (rel in cache_map and PurePosixPath(rel).as_posix()==rel
                    and all(x not in ("",".","..") for x in rel.split("/"))
                    and rel.endswith(".blood")):
                if rel not in checked_locked_sources:
                    run_bytes=canonical(run_cache_root/rel).read_bytes()
                    frozen_bytes=canonical(frozen_cache_root/rel).read_bytes()
                    require(sha(run_bytes)==cache_map[rel] and sha(frozen_bytes)==cache_map[rel],
                            "exact locked provider source bytes differ")
                    checked_locked_sources[rel]={"sha256":cache_map[rel],"bytes":len(run_bytes)}
                locked_site=rel
                classification="exact_locked_provider_source_not_projected"
        stable = (row["link_unit_hash"], row["link_unit_kind"], label, site,
                  classification, locked_site, row["source_file"],
                  row["selected_source_def"], row["calls_sha256"])
        if key in by_product:
            require(by_product[key] == stable, "contradictory duplicate Link product")
            continue
        by_product[key] = stable
        if site is not None and site not in checked_source:
            run_file = canonical(run_root / site)
            pinned_file = canonical(root / site)
            bd = run_file.read_bytes()
            require(sha(bd) == source_map[site] and sha(pinned_file.read_bytes()) == source_map[site],
                    "actual/pinned source bytes differ")
            checked_source[site] = {"sha256": source_map[site], "bytes": len(bd)}
        record = identity(row) | {
            "source_pkg": label[0], "source_ns": label[1], "source_label": label[2],
            "owner": label[3], "source_file": site, "source_site_class": classification,
            "link_unit_kind": row["link_unit_kind"], "link_unit_hash": row["link_unit_hash"],
        }
        if locked_site is not None:
            record["compiler_virtual_file"]=raw_site
            record["locked_provider_cache_site"]=locked_site
            record["locked_provider_source_sha256"]=checked_locked_sources[locked_site]["sha256"]
        if prioritize_entry:
            record["entry_static_call_distance"]=distance.get(key)
        if row["selected_source_def"]:
            require(key in observed and key in independent, "selected missing proof row")
            src = observed[key]["file"]
            require(src in selected_files, "selected observation outside requested files")
            # DevRow.name and the requested product's DefId can denote different
            # source owners for inherited/derived bodies. Retain the distinction;
            # it must not be collapsed into a name-based substitution.
            if site != src:
                selected_site_disagreements.append(record | {"selected_observation_file": src})
            ev = independent[key]
            require(ev["producer_status"] == observed[key]["status"]
                    and ev["reason"] == observed[key]["reason"], "proof gate status conflict")
            accepted = (ev["producer_status"] == "checked_instance"
                        or ev["independent_plain_proof"] is not None)
            counts["selected_independently_checked" if accepted else "selected_still_blocked"] += 1
            if not accepted:
                missing["existing_capture_proof_blocker"].append(record | {
                    "reason": ev["reason"], "producer_status": ev["producer_status"]})
        elif site is not None:
            if site in selected_files:
                # Repeating the same file request cannot be claimed to capture
                # this product. Its requested owner is absent from the captured
                # DefId set even though the observed source site is local.
                counts["outside_local_capture_products"] += 1
                missing["unselected_product_at_existing_source_site"].append(record)
            else:
                counts["additional_local_products"] += 1
                file_products[site].append(record)
        else:
            counts["outside_local_capture_products"] += 1
            missing[classification].append(record)
    require(len(by_product) == gate["data_gate"]["inventory"]["distinct_actual_link_products"],
            "distinct inventory count differs")
    require(sum(counts.values()) == len(by_product), "inventory partition incomplete")
    require(counts["selected_independently_checked"] ==
            gate["data_gate"]["checked_instance_independent_count"] +
            gate["data_gate"]["checked_plain_independent_count"], "independent checked count differs")
    require(counts["selected_independently_checked"] + counts["selected_still_blocked"] == len(observed),
            "selected products partition incomplete")
    # Deterministic batches are resource planning only. A source file larger than
    # a bound is not silently removed. The operator can authorize that batch
    # with different limits. Every actual product identity remains listed.
    batches, entries = [], []
    nproducts = nbytes = 0
    def flush():
        nonlocal entries, nproducts, nbytes
        if entries:
            batches.append({"selection": entries, "file_count": len(entries),
                            "inventory_product_count": nproducts, "source_bytes": nbytes,
                            "exceeds_requested_limit": (len(entries) > max_files
                                or nproducts > max_products or nbytes > max_source_bytes)})
        entries, nproducts, nbytes = [], 0, 0
    def group_distance(name):
        values=[distance[product(x)] for x in file_products[name] if product(x) in distance]
        return min(values) if values else None
    def group_order(name):
        d=group_distance(name) if prioritize_entry else None
        return (d is None, d if d is not None else 0,name)
    for name in sorted(file_products,key=group_order):
        items = file_products[name]
        size = checked_source[name]["bytes"]
        if entries and (len(entries) >= max_files or nproducts + len(items) > max_products
                        or nbytes + size > max_source_bytes):
            flush()
        entry={"file": name, **checked_source[name], "products": items}
        if prioritize_entry:entry["nearest_static_entry_call_distance"]=group_distance(name)
        entries.append(entry)
        nproducts += len(items)
        nbytes += size
        if nproducts > max_products or nbytes > max_source_bytes:
            flush()
    flush()
    require(sum(b["inventory_product_count"] for b in batches) == counts["additional_local_products"],
            "batch lost actual Link products")
    return {
        "schema": "exact-link-capture-plan-v1",
        "report_sha256": report_sha, "independent_gate_sha256": receipt_sha,
        "projection_sha256": projection_sha, "workspace_sha256": projection["workspace_sha256"],
        "entry": report["entry"], "entry_id": [report["entry_hi"], report["entry_lo"]],
        "target": report["target"], "source_revision": projection["source_revision"],
        "selected_source_files": selected_files, "counts": dict(counts),
        "total_distinct_actual_link_products": len(by_product),
        "additional_local_source_files": len(file_products), "batches": batches,
        "blocked_or_unlocated_products": dict(missing),
        "selected_source_site_disagreements": selected_site_disagreements,
        "exact_locked_provider_sources": checked_locked_sources,
        "ordering": {"kind":"exact_static_entry_call_distance" if prioritize_entry else "source_path",
                     "entry_call_distances_observed":len(distance) if prioritize_entry else None,
                     "unmatched_live_call_targets":unmatched,
                     "all_inventory_products_still_retained":True},
        "limits": {"max_files": max_files, "max_products": max_products,
                   "max_source_bytes": max_source_bytes},
        "new_compiler_query_executed": False, "application_conversion_claim": False,
        "caveat": "File-based capture can include extra non-Link definitions; actual Link inventory includes static close/runtime products, not observed runtime execution.",
    }


def projection_for_batch(plan_doc, original, batch, *, plan_sha, projection_sha):
    """Return a manifest the existing exact static-entry runner can consume.

    The full original source and locked-cache manifests remain byte-identical
    as JSON values. This changes only reviewed capture selection and its label.
    It does not modify any source, cache, or prior projection.
    """
    require(plan_doc["schema"] == "exact-link-capture-plan-v1"
            and plan_doc["projection_sha256"] == projection_sha
            and plan_doc["workspace_sha256"] == original["workspace_sha256"]
            and plan_doc["source_revision"] == original["source_revision"]
            and plan_doc["entry"] == original["entry"]
            and plan_doc["selected_source_files"] == original["files"]
            and plan_doc["new_compiler_query_executed"] is False
            and plan_doc["application_conversion_claim"] is False,
            "capture plan and original projection differ")
    require(type(batch) is int and 0 <= batch < len(plan_doc["batches"]),
            "capture batch index outside plan")
    item = plan_doc["batches"][batch]
    require(item["exceeds_requested_limit"] is False, "capture batch exceeds reviewed bounds")
    files = []
    for row in item["selection"]:
        name = row["file"]
        require(type(name) is str and name in original["frozen_source_files"]
                and original["frozen_source_files"][name] == row["sha256"]
                and name not in original["files"] and name not in files
                and PurePosixPath(name).as_posix() == name
                and not name.startswith("/") and ".." not in name.split("/")
                and "\\" not in name and name.endswith(".blood"),
                "capture batch source mismatch")
        files.append(name)
    require(files and len(files) == item["file_count"]
            and sum(len(row["products"]) for row in item["selection"]) ==
                item["inventory_product_count"]
            and sum(row["bytes"] for row in item["selection"]) == item["source_bytes"],
            "capture batch accounting differs")
    limits = plan_doc["limits"]
    require(len(files) <= limits["max_files"]
            and item["inventory_product_count"] <= limits["max_products"]
            and item["source_bytes"] <= limits["max_source_bytes"],
            "capture batch resource accounting differs")
    require(hash64(plan_sha) and hash64(projection_sha), "explicit plan and projection pins required")
    return original | {"target": "link-capture-" + str(batch+1), "files": files,
                       "capture_plan_sha256": plan_sha,
                       "capture_plan_batch": batch,
                       "capture_projection_parent_sha256": projection_sha}


def write_batch_projection():
    ap = argparse.ArgumentParser(description="Create a fresh runner projection from an exact capture plan")
    for name in ("plan", "projection", "out"):
        ap.add_argument("--" + name, type=Path, required=True)
    ap.add_argument("--plan-sha", required=True)
    ap.add_argument("--projection-sha", required=True)
    ap.add_argument("--batch", type=int, required=True, help="zero-based exact batch number")
    a = ap.parse_args()
    original = decode(pinned(a.projection, a.projection_sha))
    plan_doc = decode(pinned(a.plan, a.plan_sha))
    result = projection_for_batch(plan_doc, original, a.batch, plan_sha=a.plan_sha,
                                  projection_sha=a.projection_sha)
    require(a.out.is_absolute() and a.out.parent.resolve(strict=True) == a.out.parent
            and a.out.resolve() == a.out, "unsafe output")
    # Do not create output in a Git checkout or either of the prepared source/cache
    # directories. The latter are passed separately to the existing runner; do
    # not assume their names to locate or alter them.
    require(a.out.parent == a.plan.parent, "write the derived manifest next to its plan")
    with a.out.open("x", encoding="utf-8") as f:
        json.dump(result, f, sort_keys=True, indent=2)
        f.write("\n")
    print(sha(a.out.read_bytes()))


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    for name in ("report", "gate", "projection", "run-root", "source-root", "out"):
        ap.add_argument("--" + name, type=Path, required=True)
    for name in ("report-sha", "gate-sha", "projection-sha"):
        ap.add_argument("--" + name, required=True)
    ap.add_argument("--max-files", type=int, default=24)
    ap.add_argument("--max-products", type=int, default=256)
    ap.add_argument("--max-source-bytes", type=int, default=1024 * 1024)
    ap.add_argument("--run-package-cache", type=Path)
    ap.add_argument("--frozen-package-cache", type=Path)
    ap.add_argument("--prioritize-entry", action="store_true")
    a = ap.parse_args()
    report = decode(pinned(a.report, a.report_sha))
    gate = decode(pinned(a.gate, a.gate_sha))
    projection = decode(pinned(a.projection, a.projection_sha))
    result = plan(report, gate, projection, a.run_root, a.source_root,
                  a.max_files, a.max_products, a.max_source_bytes,
                  report_sha=a.report_sha, receipt_sha=a.gate_sha, projection_sha=a.projection_sha,
                  run_cache_root=a.run_package_cache, frozen_cache_root=a.frozen_package_cache,
                  prioritize_entry=a.prioritize_entry)
    # Write a single fresh plan outside both immutable source roots.
    require(a.out.is_absolute() and a.out.parent.resolve(strict=True) == a.out.parent
            and a.out.resolve() == a.out and
            all(not a.out.is_relative_to(p) for p in
                (a.run_root, a.source_root, a.run_package_cache, a.frozen_package_cache)
                if p is not None),
            "unsafe output path")
    for p, h in ((a.report, a.report_sha), (a.gate, a.gate_sha), (a.projection, a.projection_sha)):
        pinned(p, h)
    with a.out.open("x", encoding="utf-8") as f:
        json.dump(result, f, sort_keys=True, indent=2)
        f.write("\n")
    print(json.dumps({"counts": result["counts"], "batches": len(result["batches"]),
                      "new_compiler_query_executed": False}, sort_keys=True))


if __name__ == "__main__":
    try:
        import sys
        if len(sys.argv) > 1 and sys.argv[1] == "projection":
            del sys.argv[1]
            write_batch_projection()
        else:
            main()
    except (ValueError, KeyError, TypeError, OSError) as exc:
        raise SystemExit("REFUSED: " + str(exc))
