"""Fresh native dependency staging adapter for target.py's export-only route.

This module runs the trusted Blood stage executable itself. It never imports
arbitrary external stage receipts, runs a Python declaration parser, scans
candidate bindings, or chooses a dependency. It independently validates the
reported original identities, selected source masks, monotone round history,
raw successful official checker receipt, and exact copied workspace before
returning the source dictionary to the existing facts-export pipeline.
"""
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess

from checked_facts import workspace_digest
from target_closure import TargetError, Target, digest, relative, wire

BLOOD = "c3b7430d145ebedb7248e0b92a86780d14c8c211"
VERSION = "0.0.28"
HEX64 = re.compile(r"[0-9a-f]{64}\Z", re.ASCII)
DECL_KEYS = {"path","start","end","kind","name","namespace"}
DECL_KINDS = {"fn","const","struct","enum","trait","alias","service","layer","test"}
FILE_KEYS = {"path","source","root","original_sha256","staged_sha256","bytes","declarations"}


def regular(path):
    path=Path(path)
    if not path.is_absolute() or path.resolve()!=path or not path.is_file():
        raise TargetError(f"non-regular or linked native-stage file {path}")
    before=path.stat()
    data=path.read_bytes()
    after=path.stat()
    if (before.st_dev,before.st_ino,before.st_size,before.st_mtime_ns)!=(after.st_dev,after.st_ino,after.st_size,after.st_mtime_ns) or len(data)!=before.st_size:
        raise TargetError(f"native-stage file changed while reading {path}")
    return data


def hexdigest(value):
    return isinstance(value,str) and HEX64.fullmatch(value) is not None


def required(condition, reason):
    if not condition:
        raise TargetError(reason)


def source_path(path, package):
    path=relative(path)
    required(path.startswith(package+"/") and path.endswith(".blood") and not path.endswith("/package.blood"),
             f"invalid native stage source path {path}")
    return path


def decl_key(row):
    required(type(row) is dict and set(row)==DECL_KEYS, "invalid native declaration shape")
    required(type(row["start"]) is int and type(row["end"]) is int and
             isinstance(row["path"],str) and isinstance(row["kind"],str) and row["kind"] in DECL_KINDS and
             isinstance(row["name"],str) and row["name"] and isinstance(row["namespace"],str),
             "invalid native declaration identity")
    return tuple(row[k] for k in ("path","start","end","kind","name","namespace"))


def span(data,start,end):
    required(type(start) is int and type(end) is int and 0<=start<end<=len(data),
             "invalid original declaration coordinate")
    try:
        data[start:end].decode("utf-8")
    except UnicodeError as err:
        raise TargetError("original coordinate is not an exact UTF-8 range") from err
    return start,end


def checked_mask(data,ranges):
    ordered=sorted(span(data,a,b) for a,b in ranges)
    stop=0
    for a,b in ordered:
        required(a>=stop,"overlapping source mask declarations")
        stop=b
    out=bytearray(data)
    for i,b in enumerate(out):
        if b not in (10,13):
            out[i]=32
    for a,b in ordered:
        out[a:b]=data[a:b]
    return bytes(out)


def root_matches(d, symbol, namespace):
    """Check one explicitly selected reported identity, not enumerate candidates."""
    if symbol.startswith("test:"):
        return d["kind"]=="test" and d["name"]==symbol[5:] and d["namespace"]==namespace
    if d["kind"]=="test":
        return False
    if d["name"]==symbol and d["namespace"]==namespace:
        return True
    prefix=namespace+"."
    if not symbol.startswith(prefix):
        return False
    ns,name=d["namespace"],d["name"]
    if ns and ns!=namespace and not ns.startswith(prefix):
        return False
    return (name if name.startswith(prefix) or not ns else ns+"."+name)==symbol


def safe_leaf_manifest(data, namespace):
    """Independent restricted literal manifest audit, not a Blood parser.

    Full-package imports keep only a dependency/capability-free literal
    Package with optional literal Batch metadata; all other fields fail.
    """
    text=data.decode()
    token=re.compile(r'\s+|//[^\r\n]*|"(?:[^"\\\x00-\x1f]|\\.)*"|[A-Za-z_.][A-Za-z0-9_.]*|[{}\[\]:,]',re.ASCII)
    ts=[];pos=0
    while pos<len(text):
        m=token.match(text,pos)
        required(m is not None,"unsupported full-package manifest token")
        t=m.group();pos=m.end()
        if not t.isspace() and not t.startswith("//"):ts.append(t)
    i=0
    def peek():return ts[i] if i<len(ts) else None
    def take(w=None):
        nonlocal i
        v=peek();required(v is not None and (w is None or v==w),f"expected literal manifest {w}")
        i+=1;return v
    def string():
        v=take();required(v.startswith('"'),"expected manifest string")
        decoded=json.loads(v);required(type(decoded) is str,"invalid manifest string")
        return decoded
    def comma():
        if peek()==",":take(",")
    def list_of_strings(marks=False):
        take("[")
        while peek()!="]":
            if marks:required(re.fullmatch(r"\.[A-Za-z_]\w*",take(),re.ASCII) is not None,"invalid batch mark")
            else:string()
            comma()
        take("]")
    def batches():
        take("[")
        while peek()!="]":
            take("Batch");take("{");seen=set()
            while peek()!="}":
                field=take();required(field not in seen,"duplicate literal batch field");seen.add(field);take(":")
                if field=="name":string()
                elif field in ("include","exclude"):list_of_strings()
                elif field=="marks":list_of_strings(True)
                else:raise TargetError(f"unsupported literal batch field {field}")
                comma()
            required("name" in seen,"batch missing name")
            take("}");comma()
        take("]")
    take("Package");take("{");seen=set()
    while peek()!="}":
        k=take();required(k not in seen,"duplicate literal package field");seen.add(k);take(":")
        if k=="name":required(string()==namespace,"package namespace differs")
        elif k=="version":string()
        elif k=="caps":take("[");take("]")
        elif k=="batches":batches()
        else:raise TargetError(f"non-leaf package field {k}")
        comma()
    take("}")
    required(i==len(ts) and {"name","caps"}<=seen,"non-leaf package manifest")


def workspace_files(root):
    result={}
    for directory,dirs,files in os.walk(root,followlinks=False):
        folder=Path(directory)
        dirs[:]=sorted(d for d in dirs if d not in (".git",".blood","__pycache__"))
        required(all(not (folder/d).is_symlink() for d in dirs),"linked stage directory")
        for name in files:
            p=folder/name
            required(not p.is_symlink(),"linked staged entry")
            if name.endswith(".blood") or name=="package.lock":
                result[p.relative_to(root).as_posix()]=regular(p)
    return result


def _validate_preparation(prepared, spec_raw, tool_hashes):
    """Validate a preparation made by this process's fresh native invocation.

    Returns old export-receipt fields and exact selected source bytes; never
    resolves a missing name or runs the old Python closure.
    """
    spec=wire(spec_raw)
    target=Target.parse(spec)
    package=target.package
    root=prepared/"stage/pinned"
    stage=prepared/"stage"
    index=prepared/"index"
    cat_raw=regular(index/"catalog.json")
    cat=wire(cat_raw)
    live_raw=regular(stage/"receipt.json")
    live=wire(live_raw)
    required(type(cat) is dict and cat.get("version")==1 and type(cat["version"]) is int and
        cat.get("producer")=="compiler-syntax-index-v1" and cat.get("spec")==spec and
        cat.get("indexer_sha256")==tool_hashes["indexer"] and type(cat.get("files")) is list and
        type(cat.get("manifests")) is list and hexdigest(cat.get("package_manifest_sha256")),
        "invalid native compiler catalog provenance")
    required(type(live) is dict and type(live.get("version")) is int and live["version"]==1 and
        live.get("origin")=="live-official-check" and live.get("checked_live") is True and
        live.get("compiler_sha")==BLOOD and live.get("compiler_sha256")==tool_hashes["compiler"] and
        live.get("git_sha256")==tool_hashes["git"] and live.get("revision")==target.revision and live.get("spec")==spec and
        live.get("catalog_sha256")==digest(cat_raw) and hexdigest(live.get("workspace_sha256")) and
        type(live.get("files")) is list and live["files"] and type(live.get("rounds")) is list and
        type(live.get("checks")) is list and type(live.get("test_selection")) is dict and
        live.get("package_manifest_original") is target.full_package,
        "invalid or non-live native stage provenance")
    package_manifests={}
    for row in cat["manifests"]:
        required(type(row) is dict and set(row)=={"path","source","original_sha256"} and type(row["source"]) is str,
                 "invalid original package manifest record")
        path=relative(row["path"]);data=row["source"].encode()
        required(path.startswith(package+"/") and path.endswith("/package.blood") and path not in package_manifests and
                 digest(data)==row["original_sha256"],"invalid original package manifest bytes")
        package_manifests[path]=data
    manifest_path=package+"/package.blood"
    required(manifest_path in package_manifests and digest(package_manifests[manifest_path])==cat["package_manifest_sha256"],
             "missing original package manifest")
    indexed={};original_decl={}
    test_paths={p for p,s in target.symbols if s.startswith("test:")}
    for row in cat["files"]:
        path=source_path(row["path"],package)
        data=row["source"].encode()
        required(path not in indexed and digest(data)==row["original_sha256"] and
                 regular(index/"blobs"/path)==data and hexdigest(row.get("index_report_sha256")) and
                 type(row.get("test_indexed")) is bool and row["test_indexed"]==(path in test_paths) and
                 type(row.get("namespaces")) is list and type(row.get("declarations")) is list and
                 type(row.get("parse_error")) is str and type(row.get("unpositioned_calls")) is int and
                 row["unpositioned_calls"]>=0,"invalid original source index provenance")
        ns=[]
        for r in row["namespaces"]:
            required(type(r) is dict and set(r)=={"start","end"},"invalid namespace source range")
            ns.append(span(data,r["start"],r["end"]))
        decls={}
        for d in row["declarations"]:
            key=decl_key(d)
            required(d["path"]==path and key not in decls and (d["kind"]!="test" or path in test_paths),
                     "invalid catalog declaration source identity")
            span(data,d["start"],d["end"]);decls[key]=d;original_decl[key]=d
        if row["parse_error"]:
            required(not ns and not decls,"partial original index with parser refusal")
        indexed[path]={"data":data,"record":row,"namespaces":ns,"declarations":decls}
    required(indexed and list(indexed)==sorted(indexed),"unsorted or empty catalog")
    whole=set(indexed) if target.full_package else set(target.roots)
    if target.full_package:
        required(len(package_manifests)==1,"nested package in full scope")
    required(whole<=set(indexed),"unindexed requested whole roots")
    stage_manifest=regular(root/manifest_path)
    if target.full_package:
        required(stage_manifest==package_manifests[manifest_path],"original leaf manifest bytes changed")
        safe_leaf_manifest(stage_manifest,target.namespace)
    else:
        name=target.namespace.split(".")[0]
        required(stage_manifest==f'Package {{ name: "{name}", version: "0.1.0", caps: [] }}\n'.encode(),
                 "unexpected synthetic package manifest")
    required(digest(stage_manifest)==live["package_manifest_sha256"],"stage manifest SHA mismatch")
    workspace_raw=f'Workspace {{ toolchain: "{VERSION}", members: ["{package}"] }}\n'.encode()
    required(regular(root/"workspace.blood")==workspace_raw,"stage workspace manifest mismatch")
    all_selected={};final={}
    for f in live["files"]:
        required(type(f) is dict and set(f)==FILE_KEYS and type(f["root"]) is bool and type(f["bytes"]) is int and
                 type(f["declarations"]) is list and type(f["source"]) is str,"invalid live staged file record")
        path=source_path(f["path"],package)
        required(path not in final and path in indexed and f["root"]==(path in whole),"stage file root/path differs")
        original=indexed[path]
        data=f["source"].encode()
        required(f["original_sha256"]==digest(original["data"]) and f["staged_sha256"]==digest(data) and
                 f["bytes"]==len(data)==len(original["data"]) and regular(root/path)==data,
                 "staged physical/original bytes differ")
        keys=[]
        for d in f["declarations"]:
            key=decl_key(d)
            required(d["path"]==path and key in original["declarations"] and key not in all_selected,
                     "staged declaration was not in original compiler syntax index")
            keys.append(key);all_selected[key]=d
        required(keys==sorted(keys) and (not f["root"] or not keys) and (f["root"] or keys),
                 "unsorted/empty partial or duplicated whole declarations")
        final[path]=data
    required(list(final)==sorted(final),"unsorted live stage paths")
    checks,history=live["checks"],live["rounds"]
    required(1<=len(checks)<=64 and len(checks)==len(history)+1,"incomplete live fixpoint history")
    added={}
    for j,h in enumerate(history):
        required(type(h) is dict and set(h)=={"added","unresolved","other"} and type(h["added"]) is list and
                 h["added"] and type(h["unresolved"]) is list and type(h["other"]) is list and
                 h==wire(regular(stage/f"round-{j}.json")),"invalid or no-progress native round decision")
        for a in h["added"]:
            required(type(a) is dict and set(a)=={"symbol","uses","definition"} and type(a["symbol"]) is str and
                     type(a["uses"]) is list and a["uses"],"invalid recorded definition addition")
            d=a["definition"];key=decl_key(d)
            required(key in all_selected and key not in added and d["kind"]!="test" and d["path"] not in whole,
                     "unindexed, duplicate or test dependency addition")
            added[key]=d
    entries={k:d for k,d in all_selected.items() if k not in added}
    required(len(entries)==len(target.symbols),"reported initial declaration count differs")
    covered=set()
    for path,symbol in target.symbols:
        found=[key for key,d in entries.items() if d["path"]==path and root_matches(d,symbol,target.namespace)]
        required(len(found)==1 and found[0] not in covered,"reported initial root identity differs")
        covered.add(found[0])
    required(len(covered)==len(entries),"unrequested initial root")
    current=dict(entries)
    def stage_bytes(rows):
        chosen={}
        for d in rows.values():chosen.setdefault(d["path"],[]).append(d)
        result={}
        for path in sorted(whole|set(chosen)):
            orig=indexed[path]["data"]
            if path in whole:result[path]=orig
            else:result[path]=checked_mask(orig,[*indexed[path]["namespaces"],
                            *((d["start"],d["end"]) for d in chosen[path])])
        return result
    last=None
    for i,c in enumerate(checks):
        required(type(c) is dict and set(c)=={"index","exit_code","check_sha256","stderr_sha256","stage_files"} and
                 type(c["index"]) is int and c["index"]==i and type(c["exit_code"]) is int and 0<=c["exit_code"]<=255 and
                 c==wire(regular(stage/f"check-{i}.receipt.json")),"invalid actual check receipt")
        raw=regular(stage/f"check-{i}.json");err=regular(stage/f"check-{i}.stderr")
        required(digest(raw)==c["check_sha256"] and digest(err)==c["stderr_sha256"],"actual checker record bytes changed")
        current_bytes=stage_bytes(current)
        hashes=[dict(path=p,sha256=digest(data)) for p,data in sorted(current_bytes.items())]
        required(c["stage_files"]==hashes,"actual check round stage bytes differ")
        last=wire(raw)
        last_round=i+1==len(checks)
        required(type(last) is dict and last.get("stage") in ("load","check") and type(last.get("diagnostics")) is list and
                 all(type(d) is str for d in last["diagnostics"]) and
                 ((last_round and c["exit_code"]==0 and last.get("ok") is True and last["stage"]=="check" and
                  not last["diagnostics"] and last.get("packages")==[target.namespace if target.full_package else target.namespace.split(".")[0]]) or
                  (not last_round and c["exit_code"]!=0 and last.get("ok") is False and last["diagnostics"])),
                 "actual compiler did not exit at exactly the recorded fixpoint")
        if not last_round:
            for a in history[i]["added"]:
                d=a["definition"];key=decl_key(d)
                required(key not in current,"non-monotone native dependency selection")
                current[key]=d
    required(current==all_selected and stage_bytes(current)==final and hexdigest(last.get("roots")),
             "final native source mask/check root differs")
    expected_tests={}
    for path in sorted(test_paths):
        rows=[d for d in indexed[path]["declarations"].values() if d["kind"]=="test"]
        expected_tests[path]=dict(original_sha256=digest(indexed[path]["data"]),whole_file=False,
              selected=[d for d in rows if decl_key(d) in entries],unselected=[d for d in rows if decl_key(d) not in entries])
        required(expected_tests[path]["selected"],"missing selected test identity")
    required(live["test_selection"]==expected_tests,"native mixed-test identity mismatch")
    tree=workspace_files(root)
    expected_tree={**final,manifest_path:stage_manifest,"workspace.blood":workspace_raw}
    if "package.lock" in tree:expected_tree["package.lock"]=tree["package.lock"]
    required(tree==expected_tree and workspace_digest(root)==live["workspace_sha256"],"native live workspace digest differs")
    fields=dict(files={f["path"]:{k:v for k,v in f.items() if k not in ("path","source")} for f in live["files"]},
              roots=[*sorted(whole),*(f"{p}::{s}" for p,s in target.symbols)],
              rounds=history,root_files=len(whole|{d["path"] for d in entries.values()}),
              root_declarations=len(entries),selected_files=len(final),added_declarations=len(added),input_files=len(indexed),
              package_manifest={"original":target.full_package,"sha256":live["package_manifest_sha256"]},
              checked_root=last.get("roots"),checked=True,
              native_stage=dict(origin="fresh-blood-native-prepare",executable_sha256=tool_hashes["stage"],
                    syntax_indexer_sha256=tool_hashes["indexer"],git_sha256=tool_hashes["git"],
                    catalog_sha256=digest(cat_raw),live_receipt_sha256=digest(live_raw),
                    stage_workspace_sha256=live["workspace_sha256"],actual_check_rounds=len(checks),
                    original_index_files=len(indexed),checked_mask_files=len(final),
                    unpositioned_compiler_calls=sum(r["record"]["unpositioned_calls"] for r in indexed.values())))
    if expected_tests:fields["test_selection"]=expected_tests
    return fields,final,expected_tree


def validate_preparation(prepared,spec_raw,tool_hashes):
    """Bounded validation adapter; malformed wire data becomes TargetError."""
    try:
        return _validate_preparation(prepared,spec_raw,tool_hashes)
    except TargetError:
        raise
    except (KeyError,TypeError,AttributeError,UnicodeError,OSError,ValueError,IndexError) as exc:
        raise TargetError(f"malformed native stage evidence: {exc}") from exc


def git_env(home):
    return dict(PATH="/usr/bin:/bin",LC_ALL="C",HOME=str(home),
                GIT_CONFIG_NOSYSTEM="1",GIT_CONFIG_SYSTEM="/dev/null",GIT_CONFIG_GLOBAL="/dev/null",
                GIT_CONFIG_COUNT="0",GIT_NO_LAZY_FETCH="1",GIT_ALLOW_PROTOCOL="",
                GIT_PROTOCOL_FROM_USER="0",GIT_TERMINAL_PROMPT="0",GIT_OPTIONAL_LOCKS="0",GIT_PAGER="cat")


def prepare_native_stage(out,spec_file,source,compiler,stage_exe,indexer,receipt,*,git=None):
    """One fresh, explicitly pinned native dependency stage; no JSON import mode."""
    out,source,spec_file,compiler,stage_exe,indexer=map(Path,(out,source,spec_file,compiler,stage_exe,indexer))
    git=Path(git or shutil.which("git") or "").resolve()
    tools=dict(compiler=compiler,stage=stage_exe,indexer=indexer,git=git)
    hashes={k:digest(regular(p)) for k,p in tools.items()}
    spec_raw=regular(spec_file);spec=wire(spec_raw);target=Target.parse(spec)
    env=git_env(out)
    def pinned_head():
        raw=subprocess.check_output([str(git),"--no-replace-objects","--no-pager","-C",str(source),
                                     "rev-parse","--verify","HEAD"],env=env)
        return raw.decode().strip()
    required(pinned_head()==target.revision,"source revision differs before native preparation")
    prepared=out/"native-prep"
    command=[str(stage_exe),"--prepare",str(spec_file),digest(spec_raw),str(source),str(git),hashes["git"],
             str(indexer),hashes["indexer"],str(compiler),hashes["compiler"],str(prepared)]
    with (out/"native-stage.stdout").open("xb") as stdout, (out/"native-stage.stderr").open("xb") as stderr:
        result=subprocess.run(command,cwd=out,stdout=stdout,stderr=stderr,env=os.environ.copy())
    required(result.returncode==0,f"Blood-native preparation failed (exit {result.returncode}); see native-stage.stderr")
    required(pinned_head()==target.revision and regular(spec_file)==spec_raw and
             all(digest(regular(p))==hashes[k] for k,p in tools.items()),"native preparation input/executable changed")
    fields,files,tree=validate_preparation(prepared,spec_raw,hashes)
    destination=out/"pinned";destination.mkdir()
    for path,data in tree.items():
        dest=destination/relative(path);dest.parent.mkdir(parents=True,exist_ok=True)
        with dest.open("xb") as f:f.write(data)
    subprocess.run([str(git),"init","--quiet","--template=",str(destination)],env=env,check=True)
    required(workspace_digest(destination)==fields["native_stage"]["stage_workspace_sha256"] and
             all(regular(destination/p)==data for p,data in tree.items()),
             "native stage copy changed checked workspace")
    receipt.update(fields)
    return files

