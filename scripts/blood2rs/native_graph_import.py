"""Validation/copy adapter for a freshly executed Blood-native pure graph.

No Python workspace/package dependency resolver or source parser is used.
The adapter checks the native-reported order/edges, literal selected manifests,
committed-file hashes, exact raw official compiler gate and source/tree
digests, then copies the proven stage for the existing graph generation path.
There is no arbitrary external receipt import entry point.
"""
import fnmatch
import json
import os
from pathlib import Path
import re
import shutil
import subprocess

from checked_facts import workspace_digest
from native_stage_import import BLOOD,VERSION,git_env,hexdigest,regular,required
from target_closure import TargetError,digest,relative,wire

NAME=re.compile(r"[A-Za-z_][A-Za-z0-9_-]*(?:\.[A-Za-z_][A-Za-z0-9_-]*)*\Z",re.ASCII)
IDENT=re.compile(r"[A-Za-z_]\w*\Z",re.ASCII)
PART=re.compile(r"[A-Za-z0-9_.?*-]+\Z",re.ASCII)
NATIVE={".c",".cc",".cpp",".C",".m",".mm",".s",".S",".h",".hpp",".a",".so",".dylib",".dll",".lib",".o",".obj"}
NODE_KEYS={"path","crate","direct_dependencies","dependencies"}


class Literal:
    """Small independent literal metadata audit, not a dependency resolver."""
    def __init__(self,raw):
        text=raw.decode("utf-8")
        required(len(raw)<=1048576,"literal manifest over audit limit")
        tokens=[];i=0
        token=re.compile(r'"(?:[^"\\\x00-\x1f]|\\.)*"|[A-Za-z_.][A-Za-z0-9_.-]*|[{}\[\]:,]',re.ASCII)
        while i<len(text):
            if text[i].isspace():i+=1;continue
            if text.startswith("//",i):
                j=text.find("\n",i+2);i=len(text) if j<0 else j+1;continue
            if text.startswith("/*",i):
                pos=i+2;depth=1
                while depth and pos+1<len(text):
                    if text.startswith("/*",pos):depth+=1;pos+=2
                    elif text.startswith("*/",pos):depth-=1;pos+=2
                    else:pos+=1
                    required(depth<=64,"literal manifest comment depth")
                required(not depth,"unterminated literal manifest comment")
                i=pos;continue
            m=token.match(text,i)
            required(m is not None,"unsupported graph manifest token")
            t=m.group();i=m.end()
            if t.startswith('"'):
                v=json.loads(t)
                required(type(v) is str,"invalid graph manifest string")
                tokens.append(("str",v))
            elif t in "{}[]:,":tokens.append(("symbol",t))
            else:tokens.append(("word",t))
            required(len(tokens)<=32768,"manifest token count")
        self.tokens=tokens;self.i=0
    def peek(self):return self.tokens[self.i] if self.i<len(self.tokens) else None
    def take(self,kind,value=None):
        p=self.peek()
        required(p is not None and p[0]==kind and (value is None or p[1]==value),f"expected graph literal {value or kind}")
        self.i+=1;return p[1]
    def punctuation(self,s):return self.take("symbol",s)
    def comma(self):
        if self.peek()==("symbol",","):self.i+=1
    def list(self,kind):
        out=[];self.punctuation("[")
        while self.peek()!=("symbol","]"):
            out.append(self.take(kind));self.comma()
        self.punctuation("]");return out
    def record(self,label,handlers):
        """Check one named literal record with unique allowed fields."""
        self.take("word",label);self.punctuation("{");seen=set();values={}
        while self.peek()!=("symbol","}"):
            k=self.take("word");self.punctuation(":")
            required(k not in seen and k in handlers,f"unsupported or duplicate literal graph field {label}.{k}")
            seen.add(k);values[k]=handlers[k]();self.comma()
        self.punctuation("}")
        return values
    def finish(self):required(self.i==len(self.tokens),"trailing literal manifest text")


def selected_manifest(raw,name,expected_deps):
    p=Literal(raw)
    def deps():
        result=[];p.punctuation("[")
        while p.peek()!=("symbol","]"):
            d=p.record("Dep",{"name":lambda:p.take("str")})
            required(set(d)=={"name"} and NAME.fullmatch(d["name"]) is not None and d["name"] not in result,
                     "invalid/duplicate declared local dependency")
            result.append(d["name"]);p.comma()
        p.punctuation("]");return result
    def marks():
        out=p.list("word")
        required(all(v.startswith(".") and IDENT.fullmatch(v[1:]) is not None for v in out),"invalid literal batch mark")
        return out
    def batches():
        p.punctuation("[")
        while p.peek()!=("symbol","]"):
            row=p.record("Batch",{"name":lambda:p.take("str"),"include":lambda:p.list("str"),
                                  "exclude":lambda:p.list("str"),"marks":marks})
            required("name" in row,"literal batch missing name")
            p.comma()
        p.punctuation("]")
    fields=p.record("Package",{"name":lambda:p.take("str"),"version":lambda:p.take("str"),"caps":lambda:p.list("word"),
                               "deps":deps,"batches":batches})
    p.finish()
    required(fields.get("name")==name and fields.get("caps")==[] and fields.get("deps",[])==expected_deps,
             "selected literal package name/caps/direct-dependency identity differs")


def workspace_members(raw):
    p=Literal(raw)
    row=p.record("Workspace",{"toolchain":lambda:p.take("str"),"members":lambda:p.list("str")})
    p.finish();members=row.get("members")
    required(row.get("toolchain")==VERSION and type(members) is list and members and len(set(members))==len(members),
             "invalid original literal workspace")
    for v in members:
        required(all(PART.fullmatch(c) is not None and c not in (".","..",".git",".blood","std","pkg") for c in v.split("/")),
                 "unsupported original member pattern")
    return members


def member_matches(path,pattern):
    parts=path.split("/");pat=pattern.split("/")
    return len(parts)==len(pat) and all(fnmatch.fnmatchcase(p,q) for p,q in zip(parts,pat,strict=True))


def stage_files(root):
    files={}
    for directory,dirs,names in os.walk(root,followlinks=False):
        base=Path(directory)
        dirs[:]=sorted(d for d in dirs if d not in (".git",".blood","__pycache__"))
        required(all(not (base/d).is_symlink() for d in dirs),"linked graph stage directory")
        for name in sorted(names):
            p=base/name
            path=relative(p.relative_to(root).as_posix())
            files[path]=regular(p)
    return files


def _validate_graph(prepared,revision,entry,hashes):
    raw=regular(prepared/"receipt.json");r=wire(raw)
    required(type(r) is dict and type(r.get("version")) is int and r["version"]==1 and
             r.get("origin")=="live-official-graph-check" and r.get("checked_live") is True and r.get("checked") is True and
             r.get("status")=="checked" and r.get("root_package")==entry and r.get("revision")==revision and
             r.get("compiler_sha")==BLOOD and r.get("compiler_sha256")==hashes["compiler"] and r.get("git_sha256")==hashes["git"] and
             type(r.get("exit_code")) is int and r["exit_code"]==0,"not a fresh complete native graph receipt")
    order,plan=r["package_order"],r["plan"]
    required(type(order) is list and order and all(type(n) is str and NAME.fullmatch(n) is not None for n in order) and
             len(set(order))==len(order) and order[-1]==entry and type(plan) is dict and set(plan)==set(order) and
             type(r["declared_member_count"]) is int and r["declared_member_count"]>=len(order),"invalid reported native graph topology")
    original_workspace=regular(prepared/"original-workspace.blood")
    required(digest(original_workspace)==r["original_workspace_sha256"],"original workspace identity differs")
    patterns=workspace_members(original_workspace)
    preceding=[];crates=set();paths=[]
    for name in order:
        row=plan[name]
        required(type(row) is dict and set(row)==NODE_KEYS and type(row["direct_dependencies"]) is list and
                 type(row["dependencies"]) is list,"native graph node shape differs")
        path=relative(row["path"]);crate="blood2rs_"+re.sub(r"[^A-Za-z0-9_]","_",name)
        required(row["crate"]==crate and crate not in crates and path.split("/")[0] not in ("std","pkg") and
                 any(member_matches(path,p) for p in patterns) and
                 all(path!=p and not path.startswith(p+"/") and not p.startswith(path+"/") for p in paths),
                 "native graph package path/crate overlap or member mismatch")
        crates.add(crate);paths.append(path)
        direct=row["direct_dependencies"]
        required(all(type(d) is str and d in preceding for d in direct) and len(set(direct))==len(direct),
                 "native graph direct dependencies not earlier/unique")
        transitive=set(direct)
        for d in direct:transitive.update(plan[d]["dependencies"])
        required(row["dependencies"]==[d for d in preceding if d in transitive],"reported native transitive graph differs")
        preceding.append(name)
    root=prepared/"pinned"
    actual=stage_files(root)
    ws=f'Workspace {{ toolchain: "{VERSION}", members: {json.dumps(paths)} }}\n'.encode()
    required(actual.get("workspace.blood")==ws,"native graph synthetic workspace bytes differ")
    orig=r["original_file_sha256"];manifests=r["original_package_manifest_sha256"]
    required(type(orig) is dict and orig and type(r.get("original_file_count")) is int and r["original_file_count"]==len(orig) and
             type(manifests) is dict and set(manifests)=={p+"/package.blood" for p in paths} and
             type(r.get("blood_files")) is int and r["blood_files"]==sum(p.endswith(".blood") for p in orig),
             "native graph file/manifest counts differ")
    selected={}
    counts={p:0 for p in paths}
    for path,h in orig.items():
        required(relative(path)==path and hexdigest(h) and path in actual and digest(actual[path])==h,
                 "native graph committed file identity differs")
        owners=[p for p in paths if path.startswith(p+"/")]
        required(len(owners)==1 and Path(path).suffix not in NATIVE and
                 (not path.endswith("/package.blood") or path==owners[0]+"/package.blood"),
                 "native graph file outside one pure selected package")
        if path.endswith(".blood") and not path.endswith("/package.blood"):counts[owners[0]]+=1
        selected[path]=actual[path]
    required(all(counts.values()),"empty selected native graph package")
    for name in order:
        node=plan[name];path=node["path"]+"/package.blood"
        required(path in selected and manifests[path]==orig[path],"native graph package manifest hash differs")
        selected_manifest(selected[path],name,node["direct_dependencies"])
    tree={**selected,"workspace.blood":ws}
    if "package.lock" in actual:tree["package.lock"]=actual["package.lock"]
    required(tree==actual,"unexpected file in native pure graph stage")
    all_sha=digest(json.dumps({p:digest(b) for p,b in sorted(tree.items())},sort_keys=True,separators=(",",":")).encode())
    required(workspace_digest(root)==r["workspace_sha256"] and all_sha==r["staged_tree_sha256"],
             "native graph workspace/tree digest differs")
    check=regular(prepared/"check.json");errors=regular(prepared/"check.stderr");status=wire(check)
    checked=r["checked_packages"]
    required(digest(check)==r["checker_sha256"] and digest(errors)==r["checker_stderr_sha256"] and
             type(checked) is list and all(type(n) is str for n in checked) and len(checked)==len(set(checked)) and
             set(checked)==set(order) and type(status) is dict and status.get("ok") is True and
             status.get("stage")=="check" and status.get("diagnostics")==[] and status.get("packages")==checked and
             hexdigest(r["bindings"]) and status.get("bindings")==r["bindings"],
             "official native graph checker receipt is partial or not clean")
    fields=dict(revision=revision,compiler_sha=BLOOD,compiler_sha256=hashes["compiler"],package_order=order,plan=plan,
                original_file_sha256=orig,checked_packages=checked,bindings=r["bindings"],checked=True,status="checked",
                native_graph=dict(origin="fresh-blood-native-graph",executable_sha256=hashes["stage"],git_sha256=hashes["git"],
                                  receipt_sha256=digest(raw),original_workspace_sha256=r["original_workspace_sha256"],
                                  original_package_manifest_sha256=manifests,workspace_sha256=r["workspace_sha256"],
                                  staged_tree_sha256=r["staged_tree_sha256"],checker_sha256=r["checker_sha256"],
                                  checker_stderr_sha256=r["checker_stderr_sha256"],actual_checks=1,
                                  declared_member_count=r["declared_member_count"],selected_original_files=len(selected),
                                  selected_blood_sources=sum(counts.values())))
    return fields,plan,selected,tree


def validate_graph_result(prepared,revision,entry,hashes):
    try:
        return _validate_graph(prepared,revision,entry,hashes)
    except TargetError:
        raise
    except (KeyError,TypeError,AttributeError,UnicodeError,OSError,ValueError,IndexError) as exc:
        raise TargetError(f"malformed native graph evidence: {exc}") from exc


def prepare_native_graph(out,source,revision,root_package,compiler,stage_exe,receipt,*,git=None):
    """Fresh Blood-native pure graph invocation, independent validation/copy."""
    out,source,compiler,stage_exe=map(Path,(out,source,compiler,stage_exe))
    git=Path(git or shutil.which("git") or "").resolve()
    tools=dict(compiler=compiler,stage=stage_exe,git=git)
    hashes={k:digest(regular(p)) for k,p in tools.items()}
    env=git_env(out)
    def current_head():
        return subprocess.check_output([str(git),"--no-replace-objects","--no-pager","-C",str(source),
                                        "rev-parse","--verify","HEAD"],env=env).decode().strip()
    required(current_head()==revision,"source revision differs before native graph")
    prepared=out/"native-graph"
    cmd=[str(stage_exe),"--graph",str(source),revision,root_package,str(git),hashes["git"],
         str(compiler),hashes["compiler"],str(prepared)]
    with (out/"native-graph.stdout").open("xb") as stdout,(out/"native-graph.stderr").open("xb") as stderr:
        result=subprocess.run(cmd,cwd=out,stdout=stdout,stderr=stderr,env=os.environ.copy())
    required(result.returncode==0,f"Blood-native graph refused (exit {result.returncode}); see native-graph.stderr")
    required(current_head()==revision and all(digest(regular(p))==hashes[k] for k,p in tools.items()),
             "native graph input/executable changed")
    fields,plan,selected,tree=validate_graph_result(prepared,revision,root_package,hashes)
    dest=out/"pinned";dest.mkdir()
    for path,data in tree.items():
        p=dest/relative(path);p.parent.mkdir(exist_ok=True,parents=True)
        with p.open("xb") as f:f.write(data)
    subprocess.run([str(git),"init","--quiet","--template=",str(dest)],env=env,check=True)
    required(stage_files(dest)==tree and workspace_digest(dest)==fields["native_graph"]["workspace_sha256"],
             "copied native graph workspace differs")
    receipt.update(fields)
    return plan,selected
