#!/usr/bin/env python3
"""Prepare exact historical CLI refusal-test inputs, never execute a compiler.

Use pinned, caller-provided Git repositories or previously authenticated frozen
reports. A fresh compiler report with different bytes is NOT silently admitted.
"""
from __future__ import annotations

import argparse
import gzip
import hashlib
import json
from pathlib import Path, PurePosixPath
import os
import stat
import subprocess
import sys

HERE = Path(__file__).resolve().parent
EXPECTED_PIN_SHA = "7af62543d31cd5848980d40fb2bea54008593d6395628db4ecfc265945c5eff7"
SOURCE_MAP_SHA = "8510be6acb473a39779f5c28630f130447e17e8f58b4505dc2f512800fe7dec1"
SOURCE_PROJECTION = b'Workspace { toolchain: "0.0.28", members: ["std", "libs/*", "src", "dev"] }\n'
SKIP = {'.git', '.blood', '__pycache__'}


def need(condition, message):
    if not condition:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def compact(value, ascii_only=True):
    return (json.dumps(value, ensure_ascii=ascii_only, sort_keys=True,
                       separators=(',', ':'), allow_nan=False) + '\n').encode()


def unique_pairs(pairs):
    out = {}
    for key, value in pairs:
        need(key not in out, "duplicate JSON key")
        out[key] = value
    return out


def read_json(data):
    return json.loads(data.decode('utf-8'), object_pairs_hook=unique_pairs,
                      parse_constant=lambda _: (_ for _ in ()).throw(ValueError("invalid JSON constant")))


def path_is_relative(s):
    p = PurePosixPath(s)
    return (not p.is_absolute() and p.as_posix() == s
            and bool(p.parts) and all(x not in ('.', '..', '.git') for x in p.parts))


def regular(path):
    path = Path(path)
    need(path.is_absolute() and path.resolve(strict=True) == path
         and stat.S_ISREG(path.lstat().st_mode), f"nonregular or noncanonical input: {path}")
    return path


def digest_file(path):
    path = regular(path)
    with path.open('rb') as f:
        a = os.fstat(f.fileno())
        value = hashlib.file_digest(f, 'sha256').hexdigest()
        b = os.fstat(f.fileno())
    c = path.lstat()
    key = lambda s: (s.st_dev, s.st_ino, s.st_size, s.st_mtime_ns)
    need(key(a) == key(b) == key(c), f"input changed: {path}")
    return value


def pins():
    p, s = HERE/'cli15-pins.json', HERE/'workspace-file-sha256.json'
    b, m = p.read_bytes(), s.read_bytes()
    need(sha(b) == EXPECTED_PIN_SHA and sha(m) == SOURCE_MAP_SHA, "immutable pin file SHA")
    ps, source = read_json(b), read_json(m)
    need(len(source) == 2267 and all(path_is_relative(k) for k in source), "exact full source map")
    need(sha(compact(source)[:-1]) == ps['full_source_map_digest'], "full source map digest")
    digest_source = {k:v for k,v in source.items() if k.endswith('.blood') or k.split('/')[-1]=='package.lock'}
    need(len(digest_source) == ps['workspace_digest_source_count']
         and sha(compact(digest_source)[:-1]) == ps['workspace_sha256'], "native source digest")
    return ps, source


def fresh(path):
    path = Path(path).absolute()
    need(not path.exists() and not path.is_symlink(), "fresh output required")
    path.mkdir(parents=True)
    return path.resolve(strict=True)


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('xb') as f:
        f.write(data)


def git(repo, *argv):
    return subprocess.run(['git', '--no-optional-locks', '-C', str(repo), *argv],
                          check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE).stdout


def git_tree(repo, commit):
    need(git(repo, 'rev-parse', '--verify', commit+'^{commit}').decode().strip() == commit,
         "exact pinned Git commit missing")
    out = {}
    for raw in git(repo, 'ls-tree', '-rz', commit).split(b'\x00'):
        if not raw:
            continue
        head, name = raw.split(b'\t',1)
        mode, kind, oid = head.decode('ascii').split()
        n = name.decode('utf-8')
        need(n not in out, "duplicate Git tree path")
        out[n] = (mode, kind, oid)
    return out


def stage_workspace(args):
    p, source = pins()
    sb = Path(args.switchblade_repo).resolve(strict=True)
    blood = Path(args.blood_repo).resolve(strict=True)
    switch_tree = git_tree(sb,p['switchblade_commit'])
    blood_tree = git_tree(blood,p['blood_commit'])
    # The historical stage was all 1586 original Switchblade files and only
    # the 681 exact std/*.blood source blobs, with the explicit workspace
    # manifest projection. Nothing else is edited.
    need(sum(k.startswith('std/') for k in source)==681, "pinned std inventory")
    plan = []
    for rel, expected in source.items():
        repo, tree = (blood,blood_tree) if rel.startswith('std/') else (sb,switch_tree)
        need(rel in tree, "missing pinned Git path: "+rel)
        mode, kind, oid = tree[rel]
        need(kind == 'blob' and mode in ('100644','100755'), "nonregular Git blob: "+rel)
        plan.append((rel, expected, repo, oid, mode))
    out = fresh(args.out)
    for rel, expected, repo, oid, mode in plan:
        data = git(repo,'cat-file','blob',oid)
        if rel == 'workspace.blood':
            need(sha(data) == p['source_workspace_original_manifest_sha256'],
                 "original workspace.blood changed")
            data = SOURCE_PROJECTION
        need(sha(data)==expected, "pinned source mismatch: "+rel)
        dst=out/rel
        write(dst,data)
        if mode=='100755':dst.chmod(0o755)
    verify_workspace(out,source,p)
    print(json.dumps({'status':'verified exact historical workspace projection',
                      'files':len(source),'workspace_sha256':p['workspace_sha256']}))


def verify_workspace(workspace, source, p):
    workspace=Path(workspace).resolve(strict=True)
    need(workspace.is_dir(), "workspace must be a directory")
    for rel, expected in source.items():
        need(digest_file(workspace/rel)==expected, "source SHA mismatch: "+rel)
    actual={}
    for directory, dirs, files in os.walk(workspace,followlinks=False):
        here=Path(directory)
        dirs[:] = [d for d in dirs if d not in SKIP]
        for d in dirs:
            need(not (here/d).is_symlink(), "unexpected workspace symlink")
        for f in files:
            if f in SKIP:continue
            fp=here/f
            need(not fp.is_symlink(), "unexpected source symlink")
            if f.endswith('.blood') or f=='package.lock':
                actual[fp.relative_to(workspace).as_posix()]=digest_file(fp)
    need(len(actual)==p['workspace_digest_source_count']
         and sha(compact(actual)[:-1])==p['workspace_sha256'],
         "full native digest changed: missing/new .blood or package.lock")
    return workspace


def verify_reports(reports, rows):
    reports=Path(reports).resolve(strict=True)
    entries=[]
    for row in rows:
        d=reports/row['data_directory']
        f,s=d/'facts.json',d/'syntax.json'
        need(digest_file(f)==row['facts_sha256'] and f.stat().st_size==row['facts_bytes'],
             "exact fact input mismatch: "+row['relative'])
        need(digest_file(s)==row['syntax_sha256'] and s.stat().st_size==row['syntax_bytes'],
             "exact Surface input mismatch: "+row['relative'])
        sdoc=read_json(s.read_bytes())
        need(sdoc['file']==row['relative'] and sdoc['source_sha256']==row['source_sha256'],
             "Surface source binding mismatch")
        entries.append((row,f,s))
    return entries


def make_manifest(args):
    p, source=pins()
    wk=verify_workspace(args.workspace,source,p)
    rows=[r for r in p['files'] if args.scope=='cli15' or r['relative']=='src/cli_args.blood']
    if args.reports is not None:
        entries=verify_reports(args.reports,rows)
        out=fresh(args.out)
    else:
        need(args.scope=='cli-usage', "full 15-file scope requires --reports; no silent context reduction")
        out=fresh(args.out)
        for kind in ('facts','syntax'):
            gz=HERE.parent/'fixtures'/f'cli_args.{kind}.json.gz'
            data=gzip.decompress(gz.read_bytes())
            need(sha(data)==rows[0][kind+'_sha256'], "compressed fixture changed: "+kind)
            write(out/'reports'/rows[0]['data_directory']/(kind+'.json'),data)
        entries=verify_reports(out/'reports',rows)
    files=[{'relative':r['relative'],'source':str(wk/r['relative']),
            'facts':str(f),'facts_sha256':r['facts_sha256'],
            'syntax':str(s),'syntax_sha256':r['syntax_sha256']} for r,f,s in entries]
    m={'version':1,'workspace_root':str(wk),'workspace_sha256':p['workspace_sha256'],
       'exporter_sha256':p['semantic_exporter_sha256'],
       'semantic_exporter_sha256':p['semantic_exporter_sha256'],
       'syntax_exporter_sha256':p['syntax_exporter_sha256'],'files':files}
    write(out/'manifest.json',compact(m,False))
    verify_workspace(wk,source,p)
    print(json.dumps({'manifest':str(out/'manifest.json'),'sha256':sha(compact(m,False)),
                      'scope':args.scope,'files':len(files),
                      'historical_manifest_path_rebased':True}))


def normalize_exact(raw_dir, surface_dir, out):
    p, source=pins()
    raw_dir=Path(raw_dir).resolve(strict=True)
    surf=Path(surface_dir).resolve(strict=True)
    facts={}
    for group in p['raw_groups']:
        raw=regular(raw_dir/(group['name']+'.jsonl')).read_bytes()
        need(sha(raw)==group['raw_sha256'], "different actual raw group: "+group['name'])
        rec=[read_json(l) for l in raw.splitlines()]
        need([(x['kind'],x['report'].get('source_file',x['report'].get('file'))) for x in rec]
             ==[(kind,rel) for rel in group['files'] for kind in ('facts','syntax')],
             "wrong actual group order/count")
        for recrow in rec[::2]:
            r=recrow['report']; rel=r['source_file']
            need(rel not in facts and r['source_sha256']==source[rel]
                 and r['compiler_sha']==p['blood_commit'], "exact raw source/compiler binding")
            need(not {'workspace_sha256','exporter_sha256','adapter_patch_sha256'} & r.keys(),
                 "not raw producer report")
            facts[rel]={**r,'workspace_sha256':p['workspace_sha256'],
                        'exporter_sha256':p['semantic_exporter_sha256'],
                        'adapter_patch_sha256':p['adapter_patch_sha256']}
    need(set(facts)=={r['relative'] for r in p['files']}, "all 15 exact raw reports required")
    verified=[]
    for row in p['files']:
        f=facts[row['relative']]
        b=compact(f,False)
        if sha(b)!=row['facts_sha256']: b=compact(f,True)
        need(sha(b)==row['facts_sha256'] and len(b)==row['facts_bytes'],
             "normalized exact historical bytes mismatch: "+row['relative'])
        s=regular(surf/row['data_directory']/'syntax.json').read_bytes()
        need(sha(s)==row['syntax_sha256'] and len(s)==row['syntax_bytes'],
             "different V26 Surface bytes: "+row['relative'])
        verified.append((row,b,s))
    target=fresh(out)
    for row,b,s in verified:
        write(target/row['data_directory']/'facts.json',b)
        write(target/row['data_directory']/'syntax.json',s)
    verify_reports(target,p['files'])
    print(json.dumps({'status':'all 15 exact historical normalized bytes verified',
                      'new_compiler_executed':False,'files':15}))


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    commands=parser.add_subparsers(dest='command',required=True)
    q=commands.add_parser('workspace')
    q.add_argument('--switchblade-repo',required=True);q.add_argument('--blood-repo',required=True);q.add_argument('--out',required=True)
    q=commands.add_parser('manifest')
    q.add_argument('--workspace',required=True);q.add_argument('--reports');q.add_argument('--scope',choices=['cli-usage','cli15'],required=True);q.add_argument('--out',required=True)
    q=commands.add_parser('normalize')
    q.add_argument('--raw-dir',required=True);q.add_argument('--surface-dir',required=True);q.add_argument('--out',required=True)
    q=commands.add_parser('check-reports')
    q.add_argument('--reports',required=True)
    args=parser.parse_args()
    if args.command=='workspace':stage_workspace(args)
    elif args.command=='manifest':make_manifest(args)
    elif args.command=='normalize':normalize_exact(args.raw_dir,args.surface_dir,args.out)
    else:
        p,_=pins(); verify_reports(args.reports,p['files'])
        print(json.dumps({'status':'all 15 exact historical reports verified','files':15}))


if __name__=='__main__':
    main()
