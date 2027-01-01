"""Actual parser-only receipts for source-owner crosswalk. Explicit inputs only."""
from pathlib import Path
import collections,os
import baseline_core as b
need=b.need
READER_SHA='bc3541f7aabf433be00bdba9afefcc778f67ce99bd2c376ae1fc4eb58b7e770b'
def anchors(manifest_path,manifest_sha,reader,source_root,projection,projection_sha,plan_sha):
    m=b.decode(b.pinned(manifest_path,manifest_sha))
    need(m['schema']=='actual-pinned-expanded-source-syntax-v1' and m['reader_sha256']==READER_SHA and b.sha_file(reader)==READER_SHA and m['plan_sha256']==plan_sha and m['projection_sha256']==projection_sha and m['workspace_sha256']==projection['workspace_sha256'] and m['actual_syntax_only'] is True and m['compiler_semantic_query'] is False and m['host_executed'] is False and m['errors']==[] and m['all_requested_success'] is True,'actual expanded syntax-only receipt missing/mismatched')
    need(set(m['files'])==set(projection['files']),'actual expanded syntax selected file set differs')
    original=Path(m['source_root']);need(original.is_absolute() and original.resolve(strict=True)==original,'actual parser source root is noncanonical')
    result={};counts={};pins={}
    out_dir=manifest_path.parent
    for rel in projection['files']:
        row=m['files'][rel];need(set(row)=={'path','sha256','receipt_path','receipt_sha256','source_sha256'},'actual syntax manifest row differs')
        digest=projection['frozen_source_files'][rel];need(row['source_sha256']==digest,'actual parser source pin differs')
        src=b.pinned(source_root/b.u(rel),digest);need(b.pinned(original/rel,digest)==src,'parser source and actual run bytes differ')
        raw=b.pinned(Path(row['path']),row['sha256']);r=b.decode(b.pinned(Path(row['receipt_path']),row['receipt_sha256']));q=b.decode(raw)
        env={'BLOOD_OFFLINE':'1','GIT_ALLOW_PROTOCOL':'file','GIT_CONFIG_GLOBAL':'/dev/null','GIT_CONFIG_NOSYSTEM':'1','GIT_NO_LAZY_FETCH':'1','GIT_TERMINAL_PROMPT':'0','HOME':str(out_dir/'home'),'LC_ALL':'C','PATH':'/usr/bin:/bin','TMPDIR':str(out_dir/'tmp')}
        exp=['/usr/bin/nice','-n','19','/usr/bin/prlimit','--as=402653184','--',str(reader),str(original/rel),rel]
        need(r['argv']==exp and r['cwd']==str(out_dir) and r['env']==env and r['file']==rel and r['source_sha256']==digest and r['source_bytes']==len(src) and r['raw_path']==row['path'] and r['raw_sha256']==row['sha256'] and type(r['exit_code']) is int and r['exit_code']==0 and r['source_and_reader_unchanged'] is True and r['compiler_semantic_query'] is False and r['host_executed'] is False and r['canonical_payload_sha256']==b.cj(q),'actual parser command/source/output receipt differs')
        rawpath=Path(row['path']);stem=rawpath.name.removesuffix('-syntax.json');need(b.sha_file(out_dir/(stem+'-stderr.log'))==r['stderr_sha256'],'actual parser stderr receipt differs')
        need(q['file']==rel and q['source_sha256']==digest and q['source_bytes']==len(src) and type(q['version']) is int and q['version']==1 and len(q['declarations'])==r['declarations'] and len(q.get('members',[]))==r['members'] and sum(z['kind']=='unsupported' for z in q['expressions'])==r['unknown_expr'],'actual syntax report shape/source drift')
        a=collections.defaultdict(list)
        for d in q['declarations']+q.get('members',[]):
            if d.get('canonical'):a[d['canonical']].append(d)
        result[rel]=a;counts[rel]={'declarations':r['declarations'],'members':r['members'],'unsupported_expr':r['unknown_expr']}
        pins[rel]=row['sha256']
    return result,{'schema':'actual-pinned-expanded-source-anchor-crosswalk-v1','syntax_manifest_sha256':manifest_sha,'reader_sha256':READER_SHA,'actual_parser_only_files':len(result),'source_sha256_exact':True,'files':counts,'raw_report_pins':pins,'no_semantic_query':True}
