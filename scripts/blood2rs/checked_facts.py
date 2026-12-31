"""Checked Blood compiler evidence for the ordinary source emitter.

The version-2 sidecar remains compatible with the archived version-1
calls/bodies reader. The consumer binds evidence by original UTF-8 byte
spans and source digests, never by line number or by guessing from a
callee spelling. It is deliberately conservative: missing and ambiguous
evidence is audited, types are not injected as Rust text, and a Blood
view/release is not automatically a Rust move. Unsupported expression
kinds continue through the existing emitter and its diagnostics.
"""
from collections import Counter, defaultdict
from collections.abc import Mapping
from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import tomllib

SCALARS = frozenset({"bool", "f32", "f64", "u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64"})
NUMERICS = SCALARS - {"bool"}
SHA256 = re.compile(r"[0-9a-f]{64}\Z")
HEX_PIN = re.compile(r"(?:[0-9a-f]{40}|[0-9a-f]{64})\Z")
SYMBOL = re.compile(r"[A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*\Z")
STATUSES = frozenset({"exact", "ambiguous", "unavailable", "type_unavailable", "non_value", "no_graph_op"})
PHASES = frozenset({"typed", "checked"})


class FactsError(SystemExit):
    """A supplied checked report is invalid or contradicts a reviewed lowering.

    SystemExit is intentional: the emitter's per-item crash recovery must
    not silently turn rejected compiler evidence into partial Rust.
    """
    def __init__(self, message):
        super().__init__(f"Blood checked facts: {message}")


def require(ok, why):
    if not ok:
        raise FactsError(why)


def digest(data):
    return hashlib.sha256(data).hexdigest()



def workspace_digest(root):
    """Hash every staged Blood source and package lock, including manifests.

    The compiler's input is a workspace, not a single file. An exact call
    range in the same bytes is not sufficient evidence if another file's
    signatures or ownership contracts have changed. No symlinked source
    trees or special source files can escape the stage.
    """
    root=Path(root).resolve()
    require(root.is_dir(), "workspace root missing")
    entries={}
    for directory, dirs, files in os.walk(root,followlinks=False):
        base=Path(directory)
        dirs[:]=sorted(d for d in dirs if d not in (".git",".blood","__pycache__"))
        for d in dirs:
            require(not (base/d).is_symlink(), "symlink in checked workspace")
        for name in sorted(files):
            if not name.endswith(".blood") and name!="package.lock":
                continue
            p=base/name
            require(not p.is_symlink() and p.is_file(), "non-regular checked source file")
            entries[p.relative_to(root).as_posix()]=digest(p.read_bytes())
    require(entries, "empty checked workspace")
    return digest(json.dumps(entries,sort_keys=True,separators=(",",":"),ensure_ascii=True).encode())

def read_json(path):
    def unique(pairs):
        obj = {}
        for key, value in pairs:
            require(key not in obj, f"duplicate JSON member {key!r} in {path.name}")
            obj[key] = value
        return obj
    try:
        def nonfinite(value):
            raise FactsError(f"non-finite JSON value {value!r} in {path.name}")
        return json.loads(path.read_bytes(), object_pairs_hook=unique,parse_constant=nonfinite)
    except (OSError, UnicodeError, ValueError) as exc:
        raise FactsError(f"invalid report {path.name}: {exc}") from exc


def relative_file(name):
    require(isinstance(name, str) and name and "\\" not in name and "\0" not in name,
            "expected a relative source file")
    path = PurePosixPath(name)
    require(not path.is_absolute() and ".." not in path.parts and name == path.as_posix()
            and path.suffix == ".blood", f"invalid source path {name!r}")
    return name


def span(data, start, end):
    def boundary(pos):
        return pos == len(data) or data[pos] & 0xc0 != 0x80
    require(type(start) is int and type(end) is int and
            0 <= start < end <= len(data) and boundary(start) and boundary(end),
            f"invalid UTF-8 source span {start!r}..{end!r}")
    return start, end


def scalar_name(ty):
    # Not a general type parser: only reviewed representations flow into
    # primitive lowering. Complex types are retained as evidence, not
    # interpolated into Rust or guessed from pretty-printed text.
    if isinstance(ty, str):
        if ty in SCALARS:
            return ty
        if ty.startswith("std.") and ty[4:] in SCALARS:
            return ty[4:]
    return None



def ground_type(raw, world, namespace):
    """Parse a checked concrete source spelling into a known emitter type.

    Only structural forms whose names resolve unambiguously in this World
    can be used as contextual hints. Generic parameters, variant-id
    spellings, unresolved inference variables, functions, mutable views,
    arrays with dependent lengths and unknown nominal identities stay in
    the report, not in generated Rust.
    """
    if not isinstance(raw,str) or not raw or len(raw)>16384:
        return None
    import bparse
    scalar=scalar_name(raw)
    if scalar:
        return ("path",scalar,[])
    if raw=="!":
        return ("never",)
    try:
        parser=bparse.Parser(bparse.lex(raw))
        typ=parser.ty()
        if parser.c.k!="eof":
            return None
    except (bparse.SyntaxErr, IndexError, ValueError, RecursionError):
        return None
    def name_of(decl):
        name=getattr(decl,"name",None)
        ns=getattr(decl,"ns","")
        if not isinstance(name,str) or not name: return None
        return name if "." in name and name.split(".")[0]==ns.split(".")[0] else ".".join(p for p in (ns,name) if p)
    builtin={"str":0,"Vec":1,"Option":1,"Result":2,"Map":2,"Set":1}
    def validate(t):
        if not t: return None
        kind=t[0]
        if kind=="tup":
            values=[validate(x) for x in t[1]]
            return ("tup",values) if all(v is not None for v in values) else None
        if kind=="slice":
            elem=validate(t[1])
            return ("slice",elem) if elem is not None else None
        if kind!="path": return None
        name,args=t[1:]
        scalar=scalar_name(name)
        if scalar:
            return ("path",scalar,[]) if not args else None
        last=name.rsplit(".",1)[-1]
        args=[validate(a) for a in args]
        if any(a is None for a in args):
            return None
        # Never resolve an arbitrary qualified name by just the last token.
        # A user nominal must match the known declaration's exact qualified
        # name (or an unqualified name in the very same source namespace).
        if last in builtin and (name in (last,"std."+last)) and last not in getattr(world,"user",()):
            return ("path",last,args) if len(args)==builtin[last] else None
        for tab in (getattr(world,"struct",{}),getattr(world,"enum",{})):
            d=tab.get(name) or tab.get(last)
            if d is None: continue
            full=name_of(d)
            if name==full or (name==last and full==".".join(p for p in (namespace,last) if p)):
                if len(args)==len(getattr(d,"gen",())):
                    return ("path",name,args)
        return None
    val=validate(typ)
    return world.norm(val) if val is not None else None


POINT=re.compile(r"(?:entry|before|after|term):[0-9]+\Z")

def index_value(x):
    return type(x) is int and x >= 0

def point_value(x):
    return isinstance(x,str) and POINT.fullmatch(x) is not None

def checked_body(body,name):
    require(type(body) is dict and isinstance(body.get("caller"),str) and body["caller"]
            and type(body.get("loans")) is list and type(body.get("drops")) is list,
            f"malformed checked body: {name}")
    for drop in body["drops"]:
        require(type(drop) is dict and index_value(drop.get("place")) and point_value(drop.get("at")),
                f"malformed checked drop: {name}")
    for loan in body["loans"]:
        require(type(loan) is dict and loan.get("kind") in ("mut","view")
                and (loan.get("holder") is None or index_value(loan["holder"]))
                and type(loan.get("lenders")) is list and all(index_value(x) for x in loan["lenders"])
                and point_value(loan.get("starts")) and type(loan.get("ends")) is list
                and all(point_value(x) for x in loan["ends"]),f"malformed checked loan: {name}")
    return body


def is_value_body_patch(patch_sha):
    """Recognize the new private-packed producer by its exact bundled patch bytes."""
    patch=Path(__file__).resolve().parent/"experimental/compiler-facts/compiler-v2.3-value.patch"
    return isinstance(patch_sha,str) and patch.is_file() and digest(patch.read_bytes())==patch_sha


def value_body_provenance(report,name,data,*,required=False):
    """Validate receipts, not ownership or type inference.

    A ValueBody marker can only accompany an already exported complete
    checked-body record and the exact paired source declaration anchors.
    No marker means no ValueBody claim. The new producer always emits the
    marker inventory (possibly empty); older pinned producers need not.
    """
    if "value_checked_bodies" not in report and "access_body_kinds" not in report:
        require(not required, f"missing ValueBody provenance inventory: {name}")
        return []
    markers=report.get("value_checked_bodies")
    require(type(markers) is list and all(isinstance(x,str) and x for x in markers)
            and len(set(markers))==len(markers), f"invalid/duplicate ValueBody provenance: {name}")
    observations=report.get("access_body_kinds")
    require(type(observations) is list,f"missing actual Access observation inventory: {name}")
    kinds={"value","solved_header","solved_intrinsic","solved_impl_ops","solved_template",
           "solved_deferred","solved_concrete","access_unavailable","decode_unavailable"}
    ids={}
    complete_values=defaultdict(set)
    for row in observations:
        require(type(row) is dict and set(row)=={"file","caller","body","id_hi","id_lo",
                                                "kind","identity_match","facts_complete"},
                f"invalid Access observation envelope: {name}")
        caller=row["caller"]
        kind=row["kind"]
        require(row["file"]==name and isinstance(caller,str) and caller and row["body"]==caller+"#cfg"
                and all(type(row[k]) is int and 0<=row[k]<(1<<64) for k in ("id_hi","id_lo"))
                and isinstance(kind,str) and kind in kinds
                and (row["facts_complete"] is None or type(row["facts_complete"]) is bool),
                f"invalid Access observation: {name}")
        unavailable=kind in ("access_unavailable","decode_unavailable")
        require((row["identity_match"] is None and row["facts_complete"] is None) if unavailable else
                type(row["identity_match"]) is bool,f"contradictory Access observation: {name}")
        ident=(row["id_hi"],row["id_lo"])
        require(ident not in ids or ids[ident]==row,f"conflicting Access definition observation: {ident}")
        ids[ident]=row
        if kind=="value" and row["identity_match"] is True and row["facts_complete"] is True:
            complete_values[caller].add(ident)
    require(set(complete_values)==set(markers) and all(len(v)==1 for v in complete_values.values()),
            f"ValueBody markers differ from observed complete Value bodies: {name}")
    tables={k:report.get(k) for k in ("checked_bodies","declarations","expressions")}
    require(all(type(rows) is list and all(type(v) is dict for v in rows) for rows in tables.values()),
            f"ValueBody provenance requires the original semantic tables: {name}")
    for caller in markers:
        bodies=[row for row in tables["checked_bodies"] if row.get("caller")==caller]
        require(len(bodies)==1, f"ValueBody marker lacks one checked body: {caller}")
        checked_body(bodies[0],name)
        decls=[row for row in tables["declarations"]
               if row.get("caller")==caller and row.get("body")==caller+"#cfg"]
        by_phase={phase:[row for row in decls if row.get("phase")==phase]
                  for phase in ("typed","checked")}
        require(all(len(rows)==1 for rows in by_phase.values()),
                f"ValueBody marker lacks paired declaration anchors: {caller}")
        before,after=(by_phase[phase][0] for phase in ("typed","checked"))
        for row in (before,after):
            require(row.get("file")==name and isinstance(row.get("kind"),str) and row["kind"]
                    and isinstance(row.get("result"),str) and type(row.get("fails")) is list,
                    f"ValueBody declaration envelope disagrees: {caller}")
            span(data,row.get("start"),row.get("end"))
        require(all(before.get(k)==after.get(k) for k in ("file","start","end","kind","result","fails")),
                f"ValueBody declaration identity differs across phases: {caller}")
        if (index_value(after.get("op_count")) and index_value(after.get("missing_span_ops"))
                and after["op_count"]>after["missing_span_ops"]):
            require(any(row.get("caller")==caller and row.get("body")==caller+"#cfg"
                        and row.get("file")==name and row.get("phase")=="checked"
                        for row in tables["expressions"]),
                    f"ValueBody marker lacks available checked expression rows: {caller}")
    return markers


def last_read_drop_candidates(row,bodies):
    """Correlate actual Access records, without authorizing a Rust move.

    Even an exact same-place read plus immediate drop is not sufficient
    for arbitrary projection places, custom Drop effects, aliases, or
    addressable values. Export and report it, but do not change ownership.
    """
    caller=row.get("caller");op=row.get("op");args=row.get("args")
    if (row.get("status")!="exact" or row.get("phase")!="checked"
            or row.get("body")!=str(caller)+"#cfg" or not index_value(op)
            or row.get("kind") not in ("call","intrinsic") or type(args) is not list
            or len(bodies)!=1):
        return []
    drops={(d["place"],d["at"]) for d in bodies[0]["drops"]}
    return [
        {"arg":i,"place":a["place"],"local":a["local"],"op":op}
        for i,a in enumerate(args)
        if type(a) is dict and a.get("mode")=="view" and a.get("release")=="read"
        and a.get("transient") is True and a.get("lent") is False
        and type(a.get("changes")) is int and a["changes"]==0
        and index_value(a.get("place")) and index_value(a.get("local"))
        and (a["place"],f"after:{op}") in drops
    ]

def item_name(item):
    if item is None:
        return None
    original=getattr(item,"original_full",None)
    if isinstance(original,str) and original:
        return original
    kind=getattr(item,"k",None)
    if kind=="impl":
        import bparse
        return bparse.impl_caller(item) if hasattr(bparse,"impl_caller") else None
    full=getattr(item,"full",None)
    if isinstance(full,str) and full:
        return full
    name = item.tr[1] if kind=="trait" else getattr(item, "name", None)
    ns = getattr(item, "ns", "")
    if not isinstance(name, str) or not name:
        return None
    if ns and not name.startswith(ns + "."):
        return ns + "." + name
    return name


@dataclass(frozen=True)
class Choice:
    key: tuple
    rows: tuple
    ty: str | None
    raw_ty: str | None
    callee: str | None
    intrinsic: str | None


# Capture only original parser fields. In-place platform/callback rewrite
# metadata may be added later, but changed syntax fields or copied children
# cannot acquire the compiler's original source expression identity.
def source_shape(value):
    import bparse
    if isinstance(value,bparse.N):
        return ("node",value)
    if isinstance(value,(list,tuple)):
        return (type(value).__name__,tuple(source_shape(x) for x in value))
    if isinstance(value,dict):
        return ("dict",tuple((k,source_shape(v)) for k,v in value.items()))
    if isinstance(value,(str,int,float,bool,type(None))):
        return (type(value).__name__,value)
    return ("identity",value)


def snapshot_source_nodes(items,walk):
    """Record identities and original syntactic fields before legacy rewrites."""
    ignored={"com","tail","trail","line","t0","t1"}
    return {n:tuple((k,source_shape(v)) for k,v in n.__dict__.items() if k not in ignored)
            for n in walk(items)}


def unchanged_source_node(node,originals):
    if node not in originals:
        return False
    if not isinstance(originals,Mapping):
        return True
    return all(k in node.__dict__ and source_shape(node.__dict__[k])==v
               for k,v in originals[node])


def condition_records(report,name,data):
    """Validate v2.1 branch records, never reinterpret them as value IDs."""
    revision=report.get("schema_revision",0)
    require(type(revision) is int and revision in (0,1),"unknown semantic schema revision")
    if revision==0:
        require("conditions" not in report,"branch records require schema revision 1")
        return []
    rows=report.get("conditions")
    require(type(rows) is list,"schema revision 1 requires conditions")
    # The producer's branch-only receipt supplements a real typed source
    # expression; never fabricate a missing expression identity or operand.
    typed_keys={(r.get("caller"),r.get("body"),r.get("expr_id"),r.get("start"),r.get("end"))
                for r in report.get("expressions",[]) if type(r) is dict and
                r.get("phase")=="typed" and index_value(r.get("expr_id")) and
                isinstance(r.get("caller"),str) and isinstance(r.get("body"),str) and
                index_value(r.get("start")) and index_value(r.get("end"))}
    result=[];seen={}
    for r in rows:
        require(type(r) is dict and r.get("file")==name and r.get("phase")=="typed",
                f"invalid branch record in {name}")
        start,end=span(data,r.get("start"),r.get("end"))
        caller=r.get("caller");body=r.get("body")
        require(isinstance(caller,str) and caller and isinstance(body,str) and body.startswith(caller+"#")
                and index_value(r.get("expr_id")) and index_value(r.get("value_body")),
                f"invalid branch caller/identity {name}:{start}")
        require((caller,body,r["expr_id"],start,end) in typed_keys,
                f"branch missing typed source expression identity {name}:{start}")
        require(r.get("kind") in ("and","or","is","negated_is") and
                type(r.get("continues_on_true")) is bool and r.get("materialized") is False
                and r.get("value_id") is None and r.get("op") is None,
                f"branch record is not nonmaterialized evidence {name}:{start}")
        status=r.get("status");origin=r.get("type_origin");ty=r.get("result_ty")
        require(status in ("branch_checked","type_unavailable") and
                origin in ("checker_bool_materialization_rule","checker_dead_first_value") and
                (isinstance(ty,str) and ty or status=="type_unavailable" and ty is None),
                f"invalid branch type evidence {name}:{start}")
        if status=="branch_checked" and origin=="checker_bool_materialization_rule":
            require(ty=="bool",f"checked branch bool rule contradiction {name}:{start}")
        fv,fb,ft=r.get("first_value"),r.get("first_body"),r.get("first_ty")
        require((fv is None and fb is None and ft is None) or
                (index_value(fv) and index_value(fb) and (ft is None or isinstance(ft,str) and ft)),
                f"invalid actual first operand identity {name}:{start}")
        key=(start,end,caller,body,r["expr_id"],r["value_body"])
        if key in seen:
            require(r==seen[key],f"conflicting repeated branch identity {name}:{start}")
            continue
        seen[key]=r;result.append(r)
    return result


class CheckedFacts:
    def __init__(self, root, source_paths, pin, reports, *, strict=False,
                 patch_sha=None, exporter_sha=None, source_nodes=None):
        self.root = Path(root).resolve()
        self.strict = strict
        self.pin = pin
        self.paths = dict(source_paths)  # emitter file -> root-relative original
        # Keep strong references to the original AST nodes in each file.
        # A copied default argument or synthetic node can have numerically
        # identical offsets belonging to a different source file.
        self.source_nodes=source_nodes
        require(len(set(self.paths.values())) == len(self.paths), "ambiguous source mapping")
        self.reverse = {v: k for k, v in self.paths.items()}
        self.records = defaultdict(list)
        self.condition_rows = defaultdict(list)
        self.condition_count=0
        self.files = {}
        self.total = Counter()
        self.kind_counts=Counter()
        self.repeated_source_value_records=0
        self.calls = defaultdict(list)
        self.bodies = defaultdict(list)
        self.checked_bodies = defaultdict(list)
        self.verified_exporter = exporter_sha is not None
        self.verified_patch = patch_sha is not None
        self.source_sha = {}
        self.context_sha = None
        self.context_verified = True
        self.coverage = {}
        self.value_checked_body_markers={}
        self.reset_usage()

        for report in reports:
            require(type(report) is dict and type(report.get("version")) is int and report["version"] == 1
                    and type(report.get("schema")) is int and report["schema"] == 2,
                    "expected checked-sidecar schema 2 / v1 envelope")
            require(isinstance(pin, str) and HEX_PIN.fullmatch(pin) and report.get("compiler_sha") == pin,
                    "wrong compiler revision")
            for key, expected in (("adapter_patch_sha256", patch_sha), ("exporter_sha256", exporter_sha)):
                val = report.get(key)
                require(isinstance(val, str) and SHA256.fullmatch(val), f"missing/invalid {key}")
                if expected is not None:
                    require(val == expected, f"{key}: digest mismatch")
            context=report.get("workspace_sha256")
            if context is not None:
                require(isinstance(context,str) and SHA256.fullmatch(context), "invalid workspace digest")
                if self.context_sha is None:
                    self.context_sha=workspace_digest(self.root)
                require(context==self.context_sha,"stale checked workspace dependencies")
            else:
                self.context_verified=False
                require(not self.strict,"workspace digest is required for strict facts")
            rows = report.get("expressions")
            direct = report.get("calls")
            bodies = report.get("bodies")
            checked = report.get("checked_bodies",[])
            require(type(rows) is list and type(direct) is list and type(bodies) is list and type(checked) is list,
                    "missing expressions/calls/bodies")

            require(all(type(r) is dict for r in rows+direct), "expression/call records must be objects")
            rowfiles=set()
            for row in rows+direct:
                if row.get("file") is not None:
                    rowfiles.add(relative_file(row["file"]))
            name = report.get("source_file")
            if name is None and len(rowfiles) == 1:
                name = next(iter(rowfiles))
            name = relative_file(name)
            require(not rowfiles or rowfiles == {name}, f"mixed report files: {name}")
            require(name in self.reverse, f"report not in selected source files: {name}")
            require(name not in self.files, f"duplicate report for {name}")
            source = (self.root / name).resolve()
            require(source.is_relative_to(self.root) and source.is_file(), f"source outside fixture: {name}")
            data = source.read_bytes()
            try:
                data.decode("utf-8")
            except UnicodeError as exc:
                raise FactsError(f"non-UTF-8 source {name}") from exc
            require(report.get("source_sha256") == digest(data), f"stale source bytes: {name}")
            self.files[name] = self.reverse[name]
            self.source_sha[name] = report["source_sha256"]
            self.coverage[name] = report.get("coverage")
            self.value_checked_body_markers[name]=value_body_provenance(
                report,name,data,required=is_value_body_patch(report.get("adapter_patch_sha256")))
            for branch in condition_records(report,name,data):
                self.condition_rows[(name,branch["start"],branch["end"])].append(branch)
                self.condition_count+=1
            seen = {}
            for row in rows:
                require(type(row) is dict, f"malformed expression record: {name}")
                ok = row.get("status")
                require(isinstance(ok,str) and ok in STATUSES and isinstance(row.get("phase"),str) and row["phase"] in PHASES, f"invalid expression status/phase: {name}")
                self.total[ok] += 1
                if isinstance(row.get("kind"),str):
                    self.kind_counts[(row["phase"],row["kind"],ok)] += 1
                # Unavailable records may have no source span; retain their count,
                # but do not invent a location or consume them.
                start, end = row.get("start"), row.get("end")
                if ok in ("unavailable", "type_unavailable") and (start is None or end is None):
                    continue
                st, en = span(data, start, end)
                require(row.get("file") == name, f"wrong expression file: {name}")
                require(isinstance(row.get("caller"), str) and row["caller"],
                        f"missing checked body identity: {name}:{st}")
                require(isinstance(row.get("kind"), str) and row["kind"],
                        f"missing expression kind: {name}:{st}")
                expr_id = row.get("expr_id")
                require(type(expr_id) is int and expr_id >= 0 or isinstance(expr_id, str) and expr_id,
                        f"missing expression identity: {name}:{st}")
                if ok == "exact":
                    require(isinstance(row.get("ty"), str) and row["ty"],
                            f"missing exact expression type: {name}:{st}")
                key = (name, st, en)
                # Separate typed and checked records may intentionally share
                # a span. Reject a duplicated identical evidence identity.
                op=row.get("op")
                require(op is None or type(op) is int or isinstance(op,str), f"invalid op identity: {name}:{st}")
                body=row.get("body")
                require(body is None or isinstance(body,str) and body, f"invalid graph identity: {name}:{st}")
                value_id=row.get("value_id")
                value_body=row.get("value_body")
                require(all(v is None or type(v) is int and v>=0 for v in (value_id,value_body)),
                        f"invalid source expression value identity: {name}:{st}")
                identity = (key, row["caller"], body, expr_id, row["phase"], op, row["kind"], value_id, value_body)
                if identity in seen:
                    # Flow elaboration can revisit an expression and record
                    # the same source value twice. Count the raw records but
                    # collapse only byte-equivalent semantic payloads of this
                    # one kind. Conflicting data or repeated CFG ops is invalid.
                    require(row["kind"]=="expression_value" and row==seen[identity],
                            f"duplicate expression identity: {name}:{st}")
                    self.repeated_source_value_records+=1
                    continue
                seen[identity]=row
                self.records[key].append(row)

            seen_calls = set()
            for call in direct:
                require(type(call) is dict and call.get("file") == name,
                        f"invalid call record: {name}")
                st, en = span(data, call.get("start"), call.get("end"))
                require(isinstance(call.get("caller"), str) and isinstance(call.get("callee"), str)
                        and type(call.get("op")) is int and type(call.get("args")) is list
                        and isinstance(call.get("result"), str) and type(call.get("fails")) is list,
                        f"malformed direct call: {name}:{st}")
                identity = (st, en, call["caller"], call["op"])
                require(identity not in seen_calls, f"duplicate direct call record: {name}:{st}")
                seen_calls.add(identity)
                self.calls[(name, st, en)].append(call)

            for body in bodies:
                checked_body(body,name)
                self.bodies[(name, body["caller"])].append(body)
            for body in checked:
                checked_body(body,name)
                self.checked_bodies[(name,body["caller"])].append(body)
        require(self.files, "no input reports")
        self.last_read_candidates=[]
        for key,rows in self.records.items():
            for row in rows:
                for hit in last_read_drop_candidates(row,self.checked_bodies.get((key[0],row["caller"]),[])):
                    self.last_read_candidates.append({"file":key[0],"start":key[1],"end":key[2],"caller":row["caller"],**hit})

    @classmethod
    def from_path(cls, root, source_paths, pin, path, **kwargs):
        path = Path(path)
        require(path.exists(), "report path not found")
        choices = sorted(path.glob("*.json")) if path.is_dir() else [path]
        require(choices and all(x.is_file() for x in choices), "report directory is empty")
        return cls(root, source_paths, pin, [read_json(x) for x in choices], **kwargs)

    def reset_usage(self):
        self.used = set()
        self.matched = set()
        self.missing = set()
        self.ambiguous = set()
        self.unproven_origin=set()
        self.unsupported = set()
        self.route_uses = set()
        self.type_uses = set()
        self.ownership_guards = set()
        self.intrinsic_uses=set()
        self.trait_sites=set()
        self.trait_uses=set()
        self.intrinsic_sites=set()
        self.condition_uses=set()
        self.condition_unavailable=set()
        self.while_tail_control_sites=set()

    def location(self, emitter_file, node):
        path = self.paths.get(emitter_file)
        if path not in self.files:
            return None
        import bparse
        if hasattr(bparse,"fact_span"):
            loc=bparse.fact_span(node)
            st,en=loc if loc is not None else (None,None)
        else:
            st,en=getattr(node,"start",None),getattr(node,"end",None)
        if type(st) is not int or type(en) is not int or st >= en:
            return None   # generated or transformed syntax has no authoritative source span
        if self.source_nodes is not None and not unchanged_source_node(node,self.source_nodes.get(emitter_file,())):
            self.unproven_origin.add((path,st,en))
            return None
        return path, st, en

    def _while_tail_control(self, emitter_file, node, values, rows, types):
        """A bare conditional tail in a while shares synthetic Recur/Block spans.

        Pinned resolve/control.blood control_while_body follows let
        continuations and wraps a bare terminal expression in a Block
        containing a synthetic Recur. Never pick one of the shared values.
        Require the original terminal no-else If and the actual four-ID
        checker pattern with checked unit literal/fill and Never read.
        No value, call, intrinsic, ownership or scalar type is consumed.
        """
        if (node.k!="if" or node.els is not None or types!={"()","!"} or not values
                or any(r.get("kind") in ("call","intrinsic") for r in rows)
                or any(r.get("phase")!="typed" for r in values)
                or len({(r.get("body"),r.get("value_body")) for r in values})!=1):
            return False
        ids={}
        for r in values:
            key=r["expr_id"]
            val=(r["ty"],r.get("value_id"))
            if key in ids and ids[key]!=val:return False
            ids[key]=val
        ordered=sorted(ids)
        if (len(ordered)!=4 or ordered[1]!=ordered[0]+1 or ordered[2]!=ordered[3]-1):
            return False
        a,b,c,d=(ids[k] for k in ordered)
        if (tuple(v[0] for v in (a,b,c,d))!=("!","()","()","!")
                or a[1]!=d[1] or len({a[1],b[1],c[1]})!=3
                or not all(type(v[1]) is int for v in (a,b,c,d))):
            return False
        def op(kind,expr,ty,status):
            return any(r.get("phase")=="checked" and r.get("kind")==kind
                       and r.get("expr_id")==expr and r.get("ty")==ty
                       and r.get("status")==status for r in rows)
        if not (op("literal",ordered[2],"()","exact")
                and op("fill",ordered[2],None,"non_value")
                and op("read",ordered[3],"()","exact")):
            return False
        originals=self.source_nodes.get(emitter_file,{}) if self.source_nodes else {}
        if not isinstance(originals,Mapping) or not unchanged_source_node(node,originals):
            return False
        for parent in originals:
            if (getattr(parent,"k",None)!="while" or not unchanged_source_node(parent,originals)):
                continue
            block=parent.body
            if not unchanged_source_node(block,originals) or not block.stmts:
                continue
            tail=block.stmts[-1]
            if (tail.k=="expr" and tail.e is node and unchanged_source_node(tail,originals)):
                return True
        return False

    def choose(self, emitter_file, node, caller):
        key = self.location(emitter_file, node)
        if key is None:
            return None
        rows = self.records.get(key)
        if not rows:
            self.missing.add(key)
            return None
        if caller is None:
            return self._ambiguity(key,"source body identity unavailable")
        # No arbitrary resolution between different monomorphizations or
        # lowered operations sharing a source span. If both phases agree,
        # consuming their common scalar type is unambiguous.
        if caller is not None:
            match = [r for r in rows if r["caller"] == caller]
            if not match:
                return self._ambiguity(key,"checked body identity does not match the source item")
            rows = match
        if any(r["status"] == "ambiguous" for r in rows):
            return self._ambiguity(key, "ambiguous compiler evidence")
        exact = [r for r in rows if r["status"] == "exact"]
        if not exact:
            self.missing.add(key)
            return None
        if len({r["caller"] for r in exact}) != 1:
            return self._ambiguity(key, "multiple checked bodies")
        # The checker expression's elaborated returned value is authoritative.
        # Graph operations on that span may compute temporaries of completely
        # different types (e.g. a receiver, an intermediate unit or comparison).
        # Never use their arbitrary first/last type as the expression type.
        source_values = [r for r in exact if r.get("kind") == "expression_value"]
        if source_values:
            typed = source_values
        else:
            k = getattr(node, "k", None)
            eligible = {
                "int": {"literal", "scalar"}, "float": {"literal", "scalar"},
                "bool": {"literal", "scalar"}, "char": {"literal", "scalar"},
                "call": {"call", "intrinsic"}, "bin": {"scalar", "binary"},
                "un": {"scalar", "unary"}, "name": {"read", "constant", "function_value"},
                "dot": {"read", "constant", "function_value"},
            }
            typed = [r for r in exact if r.get("kind") in eligible.get(k, set())]
            # Without a checker expression result, do not infer that a
            # lowered read, make, or call necessarily represents its parent.
        type_spellings = {scalar_name(r.get("ty")) or r.get("ty") for r in typed}
        if len(type_spellings) > 1:
            if self._while_tail_control(emitter_file,node,source_values,rows,type_spellings):
                self.matched.add(key)
                self.while_tail_control_sites.add(key)
                return Choice(key,tuple(exact),None,None,None,None)
            return self._ambiguity(key, "conflicting expression value types")
        raw = next(iter(type_spellings), None)
        ty = scalar_name(raw)
        call_records = [r for r in exact if r.get("kind") in ("call", "intrinsic")]
        callees = {r["callee"] for r in call_records
                   if isinstance(r.get("callee"), str) and r["callee"]}
        intrinsics = {r["intrinsic"] for r in call_records
                      if isinstance(r.get("intrinsic"), str) and r["intrinsic"]}
        if len(callees) > 1 or len(intrinsics) > 1 or (callees and intrinsics):
            return self._ambiguity(key, "ambiguous checked callee/intrinsic")
        self.matched.add(key)
        if intrinsics:
            self.intrinsic_sites.add(key)
        if any(r.get("callee_kind")=="trait_op" or r.get("trait_name") for r in exact):
            self.trait_sites.add(key)
        if raw is None and not (callees or intrinsics):
            self.unsupported.add(key)
        return Choice(key, tuple(exact), ty, raw, next(iter(callees), None),
                      next(iter(intrinsics), None))

    def guard_condition(self, emitter_file, node, caller, kind):
        """Use a real branch receipt only at its known control-flow rule.

        Return no scalar/value hint. This does not authorize moves, a new
        graph operation, or a materialized value.
        """
        if not self.condition_rows or kind not in ("and","or","is"):return False
        key=self.location(emitter_file,node)
        if key is None or key not in self.condition_rows:return False
        rows=[r for r in self.condition_rows[key] if r["caller"]==caller and r["kind"]==kind]
        if len(rows)!=1:
            self._ambiguity(key,"ambiguous branch condition source/body identity")
            return False
        row=rows[0]
        if (row["status"]!="branch_checked" or row["type_origin"]!="checker_bool_materialization_rule"
                or row["result_ty"]!="bool" or row["continues_on_true"]!=(kind!="or")):
            self.condition_unavailable.add(key)
            if self.strict:raise FactsError(f"{key}: unavailable or contradictory checked branch rule")
            return False
        self.condition_uses.add(key)
        return True

    def _ambiguity(self, key, why):
        self.ambiguous.add(key)
        if self.strict:
            raise FactsError(f"{why}: {key[0]}:{key[1]}..{key[2]}")
        return None

    def use_scalar(self, choice):
        if choice.ty is not None:
            self.used.add(choice.key)

    def use_route(self, choice):
        self.route_uses.add(choice.key)
        if choice.intrinsic:
            self.intrinsic_uses.add(choice.key)
        if any(r.get("callee_kind")=="trait_op" for r in choice.rows):
            self.trait_uses.add(choice.key)

    def use_type(self, choice):
        self.type_uses.add(choice.key)

    def direct_call(self, choice, caller):
        if choice is None:
            return None
        rows = [r for r in self.calls.get(choice.key, ())
                if caller is None or r["caller"] == caller]
        if len(rows) > 1:
            self._ambiguity(choice.key, "multiple direct-call ownership records")
            return None
        if not rows:
            return None
        row = rows[0]
        if choice.callee is not None:
            require(row["callee"] == choice.callee, f"checked callee disagreement at {choice.key}")
        return row

    def audit(self):
        return {
            "schema": 2, "compiler_sha": self.pin,
            "verified_exporter_bytes": self.verified_exporter, "verified_patch_bytes": self.verified_patch,
            "workspace_sha256": self.context_sha,
            "verified_workspace_dependencies": self.context_verified and self.context_sha is not None,
            "source_sha256": dict(sorted(self.source_sha.items())),
            "records": dict(self.total),
            "repeated_source_value_records":self.repeated_source_value_records,
            "branch_condition_records":self.condition_count,
            "branch_condition_sites":len(self.condition_rows),
            "used_branch_condition_sites":len(self.condition_uses),
            "unavailable_branch_condition_sites":len(self.condition_unavailable),
            "unconsumed_while_tail_control_sites":len(self.while_tail_control_sites),
            "records_by_phase_kind_status": {".".join(k):v for k,v in sorted(self.kind_counts.items())}, "source_sites": len(self.records),
            "matched_sites": len(self.matched), "used_scalar_sites": len(self.used),
            "used_resolved_call_sites": len(self.route_uses),
            "ownership_guard_sites": len(self.ownership_guards),
            "checked_access_bodies": sum(len(v) for v in self.checked_bodies.values()),
            "value_checked_body_markers": {name:rows for name,rows in sorted(self.value_checked_body_markers.items()) if rows},

            "checked_loans": sum(len(b["loans"]) for v in self.checked_bodies.values() for b in v),
            "checked_owner_drops": sum(len(b["drops"]) for v in self.checked_bodies.values() for b in v),
            "same_place_read_then_drop_candidates": sorted(self.last_read_candidates,key=lambda v:(v["file"],v["start"],v["end"],v["caller"],v["op"],v["arg"])) ,
            "observed_intrinsic_sites": len(self.intrinsic_sites),
            "used_intrinsic_sites": len(self.intrinsic_uses),
            "unlowered_intrinsic_sites": [list(k) for k in sorted(self.intrinsic_sites-self.intrinsic_uses)],
            "observed_trait_sites": len(self.trait_sites),
            "used_trait_sites": len(self.trait_uses),
            "exact_but_unconsumed_sites": len(self.matched-self.used-self.route_uses-self.type_uses-self.ownership_guards),
            "missing_ast_sites": len(self.missing), "ambiguous_sites": len(self.ambiguous),
            "unproven_source_node_origins": len(self.unproven_origin),
            "unsupported_sites": len(self.unsupported),
            "unmatched_report_sites": len(set(self.records) - self.matched),
            "ambiguities": [list(k) for k in sorted(self.ambiguous)],
            "unsupported": [list(k) for k in sorted(self.unsupported)],
            "producer_coverage": self.coverage,
            "scope": "Validated scalar/ground-constructor hints, resolved direct-call guards, "
                     "and nonmaterialized branch conditions; not a proof of full AST coverage "
                     "or arbitrary ownership translation.",
        }

    def finish(self, out):
        Path(out).write_text(json.dumps(self.audit(), indent=2, sort_keys=True) + "\n")
        if self.strict:
            require(self.used or self.type_uses or self.route_uses or self.ownership_guards or self.condition_uses,
                    "no supported checked evidence consumed (see checked-facts.json)")


def configured(world, conf, root):
    """Load reports only under an explicit opt-in; ordinary generation is unchanged."""
    path = os.environ.get("B2R_CHECKED_FACTS")
    if not path:
        return None
    root = Path(root).resolve()
    source_paths = {}
    for filename in world.pkg:
        if filename.startswith("expanded/"):
            continue
        sources = [(Path(d) / filename).as_posix() for d in conf.src
                   if (root / d / filename).is_file()]
        require(len(sources) == 1, f"ambiguous source map: {filename}")
        source_paths[filename] = sources[0]
    pinned = Path(__file__).resolve().parents[2] / "conformance/upstream.toml"
    pin = tomllib.loads(pinned.read_text())["commit"]
    def optional_digest(env):
        value = os.environ.get(env)
        if not value:
            return None
        try:
            return digest(Path(value).read_bytes())
        except OSError as exc:
            raise FactsError(f"cannot verify {env}: {exc}") from exc
    from paths import part
    path = part(path, "checked Blood sidecar")
    strict=os.environ.get("B2R_FACTS_STRICT") == "1"
    patch_sha=optional_digest("B2R_CHECKED_PATCH")
    exporter_sha=optional_digest("B2R_CHECKED_EXPORTER")
    require(not strict or patch_sha is not None and exporter_sha is not None,
            "strict facts require the exact compiler patch and exporter image bytes")
    originals=getattr(world,"original_source_nodes",None)
    require(originals is not None,"original parser evidence was not captured before source transformations")
    return CheckedFacts.from_path(root, source_paths, pin, path,
        strict=strict, patch_sha=patch_sha, exporter_sha=exporter_sha,
        source_nodes=originals)
