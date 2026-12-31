"""Source-only review: compare prepared budget-reader source with prior reader.

No script or compiler executable is run. Check the recorded pinned inputs,
complete file inventory, and exact additive source changes.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path, PurePosixPath
import re
import difflib
import sys

PIN='c3b7430d145ebedb7248e0b92a86780d14c8c211'
PATCH='af6b5631772afd3eab4e0b30c2b41bc02d7093c0d7815d94d262d0952b02af56'
BUDGET_PATCH_ORIGINAL='f9e14689139c012a6f4eec68d8f1fcdc99bfe507102fef99327dc769565105dc'
BUDGET_PATCH_REVISED='f1361e8afac6fd56be2420093ad5dcbe5a68703150b69da8f79c2aa0361bd7bb'
SURFACE='aef39bd2b9b47551c0fde023b815824deae53811eadd91ecf5654e6b8bb66abd'
WIRE='cf94109f9c4a3a844687b04755e686eab121754e21d53092886c08d3866dd4ea'
ENTRY='a42f4cc1a03b84d3ce2b749af8f54d94180b0f7158bbc10b5b511bd36f9565e1'
STOCK_ELF='988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10'
PREVIOUS_READER='a9b7c20abf4aeec0018d16b176ccf382f57fef619849ebe2eb41c32b6083a605'
SHA=re.compile(r'[0-9a-f]{64}\Z')


def hash_file(p):
    h=sha256()
    with p.open('rb') as f:
        while chunk:=f.read(1024*1024):
            h.update(chunk)
    return h.hexdigest()


def inventory(root):
    root=root.resolve(strict=True)
    result={}
    for directory,dirs,files in os.walk(root,followlinks=False):
        base=Path(directory)
        dirs[:]=sorted(d for d in dirs if d!='.git')
        if any((base/d).is_symlink() for d in dirs):
            raise ValueError('symlinked compiler source directory')
        for name in sorted(files):
            p=base/name
            if p.is_symlink() or not p.is_file():
                raise ValueError('nonregular compiler source')
            result[p.relative_to(root).as_posix()]=hash_file(p)
    return result


def recorded_inventory(path):
    result={}
    for line in path.read_text().splitlines():
        digest,sep,name=line.partition('  ')
        rel=name.removeprefix('./')
        q=PurePosixPath(rel)
        if (not SHA.fullmatch(digest) or not sep or not rel or q.is_absolute()
            or '..' in q.parts or q.as_posix()!=rel or rel in result):
            raise ValueError('malformed staged source manifest')
        result[rel]=digest
    return result



def replay_wire_patch(original,patch):
    """Exact in-memory application of the one authorized unified-diff file."""
    old=original.splitlines(keepends=True)
    lines=patch.splitlines(keepends=True)
    if lines[:2]!=[b'--- a/compiler/drive/native_surface_wire.blood\n',
                   b'+++ b/compiler/drive/native_surface_wire.blood\n']:
        raise ValueError('unexpected budget patch target')
    out=[];old_pos=0;i=2
    while i<len(lines):
        m=re.fullmatch(rb'@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@\n',lines[i])
        if not m:
            raise ValueError('unexpected budget patch hunk')
        lo=int(m[1])-1;oc=int(m[2] or b'1');ns=int(m[3])-1;nc=int(m[4] or b'1')
        if not old_pos<=lo<=len(old):
            raise ValueError('overlapping wire-patch hunk')
        out.extend(old[old_pos:lo]);old_pos=lo;i+=1
        if ns!=len(out):
            raise ValueError('wire-patch new hunk position mismatch')
        before=after=0
        while i<len(lines) and not lines[i].startswith(b'@@ '):
            p=lines[i][:1];content=lines[i][1:];i+=1
            if p in (b' ',b'-'):
                if old_pos>=len(old) or old[old_pos]!=content:
                    raise ValueError('wire-patch context mismatch')
                old_pos+=1;before+=1
            if p in (b' ',b'+'):
                out.append(content);after+=1
            if p not in (b' ',b'+',b'-'):
                raise ValueError('extra wire-patch target')
        if (before,after)!=(oc,nc):
            raise ValueError('wire-patch line counts differ')
    out.extend(old[old_pos:])
    return b''.join(out)


def replay(prepared,previous,producer,patch,stock,prior_reader):
    if (prepared/'compiler-pin.txt').read_text().strip()!=PIN:
        raise ValueError('wrong pinned compiler source')
    source=prepared/'src'
    observed=inventory(source)
    if observed!=recorded_inventory(prepared/'staged-source.sha256'):
        raise ValueError('staged compiler bytes differ from recorded manifest')
    prior=inventory(previous)
    if observed.keys()!=prior.keys():
        raise ValueError('prior/prepared source inventory changed')
    changed={k for k,v in observed.items() if v!=prior[k]}
    surface='compiler/drive/native_surface.blood'
    wire='compiler/drive/native_surface_wire.blood'
    entry='compiler/drive/native_syntax_entry.blood'
    if changed!={surface,wire}:
        raise ValueError('unexpected reader source changes: '+repr(sorted(changed)))
    inputs={
      'verified_v2.1_patch':(patch,PATCH),

      'producer_surface_template':(producer/'native_surface.blood.in',SURFACE),
      'producer_syntax_entry_template':(producer/'native_syntax_entry.blood.in',ENTRY),
      'prepared_surface':(source/surface,SURFACE),
      'prepared_wire':(source/wire,WIRE),
      'prepared_entry':(source/entry,ENTRY),
      'stock_linux_toolchain':(stock,STOCK_ELF),
      'previous_syntax_exporter':(prior_reader,PREVIOUS_READER),
    }
    verified={}
    for label,(p,h) in inputs.items():
        actual=hash_file(p)
        if actual!=h:
            raise ValueError('pinned producer input hash mismatch: '+label)
        verified[label]=actual
    patch_path=producer/'budget-wire-extension.patch'
    current_patch=hash_file(patch_path)
    if current_patch not in (BUDGET_PATCH_ORIGINAL,BUDGET_PATCH_REVISED):
        raise ValueError('unknown budget wire patch revision')
    # The whitespace-clean hunk revision is allowed only because applying it
    # to the exact prior bytes independently produces the same prepared wire.
    if replay_wire_patch((previous/wire).read_bytes(),patch_path.read_bytes())!=(source/wire).read_bytes():
        raise ValueError('budget patch does not reconstruct prepared wire')
    verified['current_budget_wire_extension']=current_patch
    recorded={}
    for line in (prepared/'input-sha256.txt').read_text().splitlines():
        h,sep,name=line.partition('  ')
        if not SHA.fullmatch(h) or not sep or Path(name).name in recorded:
            raise ValueError('invalid producer input receipt')
        recorded[Path(name).name]=h
    if (recorded.get('budget-wire-extension.patch') not in (BUDGET_PATCH_ORIGINAL,BUDGET_PATCH_REVISED)
        or recorded.get('native_surface.blood')!=SURFACE
        or recorded.get('native_surface_wire.blood')!=WIRE
        or recorded.get('native_syntax_entry.blood')!=ENTRY
        or STOCK_ELF not in recorded.values() or PATCH not in recorded.values()):
        raise ValueError('prepared source input receipt differs')
    verified['prepared_recorded_budget_wire_extension']=recorded['budget-wire-extension.patch']
    changes={}
    for k in sorted(changed):
        lines=difflib.unified_diff((previous/k).read_text().splitlines(),
                                  (source/k).read_text().splitlines(),
                                  fromfile='prior/'+k,tofile='prepared/'+k,lineterm='')
        changes[k]=dict(prior_sha256=prior[k],prepared_sha256=observed[k],
                        diff='\n'.join(lines))
    recipe=(producer/'build_syntax_reader_from_combined.sh').read_text()
    required=(PIN,PATCH,SURFACE,WIRE,ENTRY,'git apply --check','git -C "$upstream" archive',
              'mkdir "$out"','build --offline --dev blood.drive.native_syntax_main',
              'staged-source.sha256','BLOOD_SYNTAX_PREPARE_ONLY',
              'cp --reflink=auto -a','MemAvailable:')
    if not all(r in recipe for r in required):
        raise ValueError('reader recipe no longer matches reviewed textual contract')
    return dict(compiler_sha=PIN,source_files=len(observed),verified_inputs=verified,
        stage_manifest_sha256=hash_file(prepared/'staged-source.sha256'),
        recipe_sha256=hash_file(producer/'build_syntax_reader_from_combined.sh'),
        changes=changes,note='Source-only byte comparison and recipe textual review. '
             'No parser build/execution, no claim of executable equivalence, '
             'no assumption that cache contents are safe to copy while active.')


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('prepared','previous','producer','patch','stock','prior-reader'):
        p.add_argument('--'+name,type=Path,required=True)
    a=p.parse_args()
    r=replay(a.prepared,a.previous,a.producer,a.patch,a.stock,a.prior_reader)
    print(json.dumps(r,sort_keys=True,indent=2))
