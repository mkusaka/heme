"""Connect exact checked declaration anchors to the original emitter's reviewed calls.

Capture proofs while the source AST is still original. The same CheckedFacts
instance supplies scalar/ownership evidence. Later emission may only use
a recorded proof for the exact original node and the same original
declaration objects. This does not authorize arbitrary new dispatch,
dynamic trait resolution, or Rust ownership transfers.
"""
from collections import Counter
from dataclasses import asdict
import json
import os
from pathlib import Path

from checked_facts import FactsError, digest, item_name, require
from namespace_binding import NamespaceBindings, ReportInput, _nodes
from namespace_plan import NamespacePlan, Unit
from target_closure import relative, wire


class CanonicalRoutes:
    def __init__(self, bindings, paths, items):
        self.bindings=bindings
        self.facts=bindings.facts
        self.paths=paths
        self.proofs={}
        self.outcomes=Counter()
        self.anchors={}
        for emitter, tree in items.items():
            file=paths[emitter]
            for node in _nodes(tree):
                if (node.k in ("fn","trait") and type(node.start) is int and type(node.end) is int):
                    key=(file,node.start,node.end)
                    require(key not in self.anchors,"ambiguous original canonical declaration anchor")
                    self.anchors[key]=node
            for item in tree:
                caller=item_name(item)
                for node in _nodes(item):
                    if node.k!="call":continue
                    result=bindings.bind_call(emitter,node,item=item,caller=caller)
                    self.outcomes[result.status]+=1
                    require(node not in self.proofs,"ambiguous original call node")
                    self.proofs[node]=result
        self.reset_usage()

    def reset_usage(self):
        self.used={}

    def _proof(self, file, node, caller, callee, choice):
        hit=self.proofs.get(node)
        if hit is None or not hit.resolved:
            why=hit.status if hit is not None else "no original call proof"
            raise FactsError(f"{choice.key}: checked canonical route has no exact target anchor ({why})")
        row=hit.receipt
        require(row.caller==caller and row.callee==callee and
                row.source.location==(self.paths[file],choice.key[1],choice.key[2]) and
                row.source.location==choice.key,
                f"{choice.key}: canonical caller/source/target identity disagrees")
        return row

    def direct(self,file,node,caller,callee,choice,declaration):
        row=self._proof(file,node,caller,callee,choice)
        require(row.callee_kind=="slot" and row.target.space=="value" and
                row.target.full==callee and
                self.anchors.get(row.binding.declaration.location) is declaration and
                row.binding.declaration==row.definition_anchor,
                f"{choice.key}: actual emitted function does not match checked target declaration")
        self.used[choice.key]=row

    def trait(self,file,node,caller,callee,choice,owner,method,member):
        row=self._proof(file,node,caller,callee,choice)
        require(row.callee_kind=="trait_op" and row.target.space=="method" and
                row.target.full==callee and row.member==member and
                self.anchors.get(row.definition_anchor.location) is owner and
                self.anchors.get(row.binding.declaration.location) is method,
                f"{choice.key}: actual trait owner/member does not match checked declaration anchor")
        self.used[choice.key]=row

    def finish(self,out):
        audit={"schema":1,"scope":"exact checked user direct/trait routes, not legacy or dynamic dispatch",
               "workspace_sha256":self.bindings.workspace_sha256,
               "report_sha256":dict(self.bindings.report_sha256),
               "original_calls":len(self.proofs),"outcomes":dict(sorted(self.outcomes.items())),
               "available_exact_call_bindings":sum(x.resolved for x in self.proofs.values()),
               "used_canonical_routes":len(self.used),
               "used":[asdict(row) for _,row in sorted(self.used.items())]}
        Path(out).write_text(json.dumps(audit,sort_keys=True,indent=2)+"\n")


def configured(world,conf,root):
    catalog_path=os.environ.get("B2R_CANONICAL_CATALOG")
    if not catalog_path:return None
    require(os.environ.get("B2R_FACTS_STRICT")=="1" and os.environ.get("B2R_STRICT_SOURCE")=="1",
            "canonical route verification requires strict original-source facts")
    root=Path(root).resolve()
    catalog_path=Path(catalog_path).resolve(strict=True)
    catalog=wire(catalog_path.read_bytes())
    require(type(catalog) is dict and type(catalog.get("schema")) is int and catalog["schema"]==1
            and type(catalog.get("files")) is list,
            "invalid canonical facts catalog")
    import tomllib
    pin=tomllib.loads((Path(__file__).resolve().parents[2]/"conformance/upstream.toml").read_text())["commit"]
    require(catalog.get("compiler_sha")==pin,"wrong pinned canonical compiler revision")
    patch=Path(os.environ.get("B2R_CHECKED_PATCH","")).resolve(strict=True)
    exporter=Path(os.environ.get("B2R_CHECKED_EXPORTER","")).resolve(strict=True)
    require(digest(patch.read_bytes())==catalog.get("adapter_patch_sha256") and
            digest(exporter.read_bytes())==catalog.get("exporter_sha256"),
            "canonical report producer identity changed")
    paths={};items={};units=[]
    for emitter,(tree,_) in world.pkg.items():
        candidates=[(Path(directory)/emitter).as_posix() for directory in conf.src
                    if (root/directory/emitter).is_file()]
        require(len(candidates)==1,"canonical call source mapping is missing or ambiguous")
        file=candidates[0]
        data=(root/file).read_bytes()
        paths[emitter]=file;items[emitter]=tree
        units.append(Unit.from_items(file,data,tree,default_namespace=conf.ns))
    reports={};factsdir=Path(os.environ["B2R_CHECKED_FACTS"]).resolve(strict=True)
    for row in catalog["files"]:
        require(type(row) is dict and row.get("relative") in paths.values()
                and row["relative"] not in reports,"unexpected canonical source file")
        path=factsdir/relative(row.get("facts_file"))
        require(path.resolve()==path and path.is_file() and digest(path.read_bytes())==row.get("facts_sha256"),
                "canonical sidecar bytes or path changed")
        reports[row["relative"]]=ReportInput(path,row["facts_sha256"])
    require(set(reports)==set(paths.values()),"incomplete canonical report file set")
    plan=NamespacePlan(units)
    bindings=NamespaceBindings.from_paths(plan,root,paths,catalog["compiler_sha"],reports,
                                          items=items,patch_file=patch,exporter_file=exporter,
                                          allow_user_sibling_private=True)
    require(bindings.workspace_sha256==catalog.get("workspace_sha256"),
            "canonical checked workspace differs")
    return CanonicalRoutes(bindings,paths,items)
