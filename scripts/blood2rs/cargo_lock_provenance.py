"""Bind a generated target crate's actual dependency resolution to Heme's lock.

Seed the generated crate with the pinned workspace lock and resolve offline;
only the generated root package may be new. No registry/git version or
checksum drift is accepted, and every active path package must resolve to
the exact trusted Heme crate. This does not compile or execute code.
"""
from collections import Counter
from pathlib import Path
import re
import tomllib

from target_closure import TargetError, digest


def identities(raw):
    try:lock=tomllib.loads(raw.decode())
    except (UnicodeError,ValueError) as exc:raise TargetError("invalid Cargo lock") from exc
    if not isinstance(lock.get("package"),list) or not lock["package"]:
        raise TargetError("missing Cargo lock package identities")
    result={}
    for row in lock["package"]:
        if not isinstance(row,dict) or not all(
                isinstance(row.get(k),str) and row[k] for k in ("name","version")):
            raise TargetError("invalid Cargo package identity")
        name,version,source=row["name"],row["version"],row.get("source")
        if source is not None and not isinstance(source,str):
            raise TargetError("invalid Cargo source identity")
        checksum=row.get("checksum")
        if source and source.startswith("registry+"):
            if not isinstance(checksum,str) or not re.fullmatch(r"[0-9a-f]{64}",checksum):
                raise TargetError(f"missing pinned registry checksum: {name}")
        elif source and source.startswith("git+"):
            if not re.search(r"#[0-9a-f]{40}(?:[0-9a-f]{24})?$",source):
                raise TargetError(f"non-pinned git dependency: {name}")
        elif source is not None:
            raise TargetError(f"unreviewed Cargo source: {name}")
        elif checksum is not None:
            raise TargetError("path package has a registry checksum")
        key=(name,version,source)
        if key in result:raise TargetError("duplicate Cargo lock package")
        result[key]=checksum
    return result


def verify(base_lock, actual_lock, metadata, crate, heme):
    base=identities(base_lock)
    actual=identities(actual_lock)
    crate=Path(crate).resolve();heme=Path(heme).resolve()
    if (not isinstance(metadata,dict) or metadata.get("workspace_root")!=str(crate)
            or type(metadata.get("packages")) is not list
            or not isinstance(metadata.get("resolve"),dict)
            or not isinstance(metadata["resolve"].get("root"),str)
            or metadata.get("workspace_members")!=[metadata["resolve"]["root"]]):
        raise TargetError("Cargo metadata did not resolve the single generated root")
    root_id=metadata["resolve"]["root"]
    roots=[];seen=set();paths=[]
    for row in metadata["packages"]:
        if type(row) is not dict or not all(
                isinstance(row.get(k),str) and row[k] for k in ("name","version","id","manifest_path")):
            raise TargetError("incomplete Cargo metadata package")
        key=(row["name"],row["version"],row.get("source"))
        if key in seen or key not in actual:
            raise TargetError("ambiguous Cargo metadata or package absent from resolved lock")
        seen.add(key)
        if row["id"]==root_id:
            if key[2] is not None or row["manifest_path"]!=str(crate/"Cargo.toml"):
                raise TargetError("generated Cargo root has an unexpected identity")
            roots.append(key)
        elif key[2] is None:
            # The path package's declared name, not an arbitrary same-name
            # manifest elsewhere, fixes the actual runtime implementation.
            expected=heme/"crates"/key[0]/"Cargo.toml"
            p=Path(row["manifest_path"])
            if p!=expected or p.resolve()!=p or not p.is_file():
                raise TargetError(f"unreviewed local Cargo package {key[0]}: {p}")
            m=tomllib.loads(p.read_text())
            if m.get("package",{}).get("name")!=key[0]:
                raise TargetError("local Cargo manifest name differs")
            paths.append({"name":key[0],"version":key[1],"manifest_sha256":digest(p.read_bytes())})
    if len(roots)!=1:
        raise TargetError("missing exact generated Cargo root")
    root=roots[0]
    for key,checksum in actual.items():
        if key==root:continue
        if key not in base or base[key]!=checksum:
            raise TargetError(f"Cargo dependency differs from pinned Heme lock: {key[:2]}")
    external=[{"name":k[0],"version":k[1],"source":k[2],"checksum":v}
              for k,v in sorted(actual.items(),key=lambda x:(x[0][0],x[0][1],x[0][2] or "")) if k[2]]
    return {"workspace_lock_sha256":digest(base_lock),"generated_lock_sha256":digest(actual_lock),
            "generated_root":{"name":root[0],"version":root[1]},
            "active_local_runtime":sorted(paths,key=lambda p:p["name"]),
            "external_locked_packages":external,
            "counts":{"resolved_lock_packages":len(actual),"external_packages":len(external),
                      "active_local_runtime":len(paths)},
            "all_dependencies_pinned":True}
