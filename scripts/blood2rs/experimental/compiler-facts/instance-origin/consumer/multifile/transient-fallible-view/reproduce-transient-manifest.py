#!/usr/bin/env python3
"""Replay only exact previously observed non-executing raw static data.

Never invokes a compiler, test or application. Exact historical byte matching
is not a new independent proof or authorization for executing unknown source.
"""
import argparse, collections, hashlib, json, os, stat
from pathlib import Path
COMPILER='c3b7430d145ebedb7248e0b92a86780d14c8c211'
WORKSPACE='884e32ff128feb1f3c135916c7f7b47c9fc52471d8c181a309cc12ebb3d15c5c'
READER='164e0f38f9b90f168b64cf16d4094498152c5c505faaa91519d6f6968bb584af'
SYNTAX='bc3541f7aabf433be00bdba9afefcc778f67ce99bd2c376ae1fc4eb58b7e770b'
PATCH='9a2570bde73ab293277830556fc6fc72128b5374aff181e5de52da0ec1968d07'
APP=('app/parse_next.blood','app/parse_next_tests.blood')
NORMAL=(*APP,'std/parse.blood')
RAW={'normal':'76e60c212ac6ff4a1026a28586e22d88526838292c7f776f19d213cbb9a0fb4a',
     'closed':'780b5176af8f37d23d8452e8ee0489c13e8dce0935d57c29723c43f0a79b19f6',
     'root_syntax':'9b87499bf0b212ba91ee2e44530548d3a9d69807caa9b93a37e4efa7eb755f99',
     'test_syntax':'1d09008ea348c0a93bc3f9d9d933b354c9c70f72fd0abca98fb8811f9e7c74b1'}
NORMALIZED={'app/parse_next.blood':'5b67b88f0cf96984eec450c8ecec48170b88a414ac909acfb3bd59cfbab47004',
            'app/parse_next_tests.blood':'26f7a79d7578d692457db743a6adf6a281a3313c01ce4cffe01e297b3627a7ba'}
def need(ok,message):
    if not ok:raise ValueError(message)
def sha(raw):return hashlib.sha256(raw).hexdigest()
def canon(obj):return json.dumps(obj,sort_keys=True,separators=(',',':'),ensure_ascii=True).encode()
def formatted(obj):return (json.dumps(obj,sort_keys=True,ensure_ascii=False,indent=2)+'\n').encode()
def regular(path):
    need(path.is_absolute() and path.resolve(strict=True)==path and stat.S_ISREG(path.lstat().st_mode),'exact canonical regular file')
    return path.read_bytes()
def workspace(root):
    need(root.is_absolute() and root.resolve(strict=True)==root and root.is_dir(),'canonical source workspace')
    files={}
    for directory,dirs,names in os.walk(root,followlinks=False):
        p=Path(directory)
        for d in dirs[:]:
            need(not (p/d).is_symlink(),'symlink in workspace')
            if p==root and d=='.git':dirs.remove(d)
        for n in names:
            f=p/n
            need(not f.is_symlink(),'symlink in workspace')
            files[f.relative_to(root).as_posix()]=sha(regular(f))
    need(len(files)==685 and sha(canon(files))==WORKSPACE,'wrong exact 685-file source workspace')
    return files
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for key in ('workspace','normal','closed','root-syntax','test-syntax','out'):p.add_argument('--'+key,type=Path,required=True)
    a=p.parse_args();files=workspace(a.workspace);rs={}
    for key,h in RAW.items():
        raw=regular(getattr(a,key));need(sha(raw)==h,'exact historical '+key+' differs; obtain a new independent proof, do not change pins')
        rs[key]=raw
    out=a.out
    need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and not out.exists() and not out.is_symlink() and not out.is_relative_to(a.workspace),'fresh canonical output outside source')
    normalized={};kinds=collections.Counter()
    for line in rs['normal'].splitlines():
        row=json.loads(line);kinds[row['kind']]+=1
        if row['kind']!='facts':continue
        report=row['report'];rel=report['source_file']
        need(rel in NORMAL and rel not in normalized and report['source_sha256']==files[rel] and report['compiler_sha']==COMPILER,'exact report identity')
        need(all(k not in report for k in ('workspace_sha256','exporter_sha256','adapter_patch_sha256')),'conflicting envelope fields')
        raw=formatted({**report,'workspace_sha256':WORKSPACE,'exporter_sha256':READER,'adapter_patch_sha256':PATCH})
        if rel in NORMALIZED:need(sha(raw)==NORMALIZED[rel],'normalized historical facts differ')
        normalized[rel]=raw
    need(set(normalized)==set(NORMAL) and kinds=={'facts':3,'syntax':3},'exact normal report cohort')
    surfaces=dict(zip(APP,(a.root_syntax,a.test_syntax)))
    for rel,k in zip(APP,('root_syntax','test_syntax')):
        s=json.loads(rs[k]);need(s['file']==rel and s['source_sha256']==files[rel] and s['source_bytes']==(a.workspace/rel).stat().st_size,'exact Surface source coordinates')
    c=json.loads(rs['closed'])
    need(c['entry']=='app.main' and c['compiler_sha']==COMPILER and c['target']=='x86_64-unknown-linux-gnu'
         and len(c['link_products'])==471 and len(c['instances'])==26,'exact previously observed closed report')
    # All raw bytes already match the independent accepted historical proof.
    # Never give new authority to the other fifteen selected products.
    out.mkdir(mode=0o700)
    rows=[]
    for rel,raw in normalized.items():
        dst=out/(rel.replace('/','__')+'.facts.json');dst.write_bytes(raw)
        if rel in APP:
            rows.append({'relative':rel,'source':str(a.workspace/rel),'facts':str(dst),'facts_sha256':sha(raw),'syntax':str(surfaces[rel]),'syntax_sha256':sha(surfaces[rel].read_bytes())})
    rows.sort(key=lambda r:APP.index(r['relative']))
    manifest={'version':1,'workspace_root':str(a.workspace),'workspace_sha256':WORKSPACE,'exporter_sha256':READER,
              'semantic_exporter_sha256':READER,'syntax_exporter_sha256':SYNTAX,'files':rows}
    dst=out/'manifest.json';dst.write_bytes(formatted(manifest))
    need(workspace(a.workspace)==files,'workspace changed')
    print(json.dumps({'scope':'exact historical static raw byte replay only','actual_new_compiler_or_test_executed':False,
                      'workspace_sha256':WORKSPACE,'normalized_facts_sha256':{r['relative']:r['facts_sha256'] for r in rows},
                      'new_path_rebased_manifest_sha256':sha(dst.read_bytes())},sort_keys=True))
if __name__=='__main__':main()
