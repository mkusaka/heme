#!/usr/bin/env python3
"""Offline byte regeneration of the 16+10+8 historical refusal controls.

Without the original 15-input archive, 32 of 34 mutation bytes are checked.
With it, all 34 are checked. No Blood or Rust process is launched.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode=True
import common.prepare_original as original

HERE=Path(__file__).resolve().parent


def run(path,*args,cwd=None):
    subprocess.run([sys.executable,'-B',str(path),*map(str,args)],
                   cwd=cwd or HERE,check=True)


def data_only_manifest(archive_root,out):
    """Make an explicitly selected-only manifest for offline Python tests.

    Never use this output for native replay; the complete 2267-file workspace
    is not supplied by the data archive and strict native preflight refuses it.
    """
    p, _=original.pins()
    archive_root=Path(archive_root).resolve(strict=True)
    w=archive_root/'source-check'
    report_entries=original.verify_reports(archive_root/'reports',p['files'])
    files=[]
    for row,f,s in report_entries:
        src=w/row['relative']
        original.need(original.digest_file(src)==row['source_sha256'],
                      'exact historical selected source SHA mismatch')
        files.append({'relative':row['relative'],'source':str(src),
                      'facts':str(f),'facts_sha256':row['facts_sha256'],
                      'syntax':str(s),'syntax_sha256':row['syntax_sha256']})
    manifest={'version':1,'workspace_root':str(w),'workspace_sha256':p['workspace_sha256'],
              'exporter_sha256':p['semantic_exporter_sha256'],
              'semantic_exporter_sha256':p['semantic_exporter_sha256'],
              'syntax_exporter_sha256':p['syntax_exporter_sha256'],'files':files}
    original.write(out,original.compact(manifest,False))
    return out


def check_v7_summary(p, expected_count, scope):
    v=original.read_json(p.read_bytes())
    original.need(v['scope']==scope and len(v['controls'])==expected_count
                  and v['native_consumer_executed'] is False
                  and v['status']=='historical_mutation_bytes_reproduced_not_native_execution',
                  'v7 offline mutation summary')
    pins=original.read_json((HERE/'v7-r5b/historical-pins.json').read_bytes())['scopes'][scope]['cases']
    original.need({r['tag']:r['mutated_facts_sha256'] for r in v['controls']}
                  =={name:row['mutated_facts_sha256'] for name,row in pins.items()},
                  'v7 exact historical mutation hashes')


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    g=parser.add_mutually_exclusive_group()
    g.add_argument('--archived-input-dir',type=Path,help='extracted original CLI15 data-only archive')
    g.add_argument('--full-manifest',type=Path,help='existing exact complete original CLI15 native manifest')
    a=parser.parse_args()
    v5=HERE/'v5';v6=HERE/'v6';v7=HERE/'v7-r5b'
    original.pins()
    run(v5/'generate_v5_controls.py','verify-data')
    subprocess.run([sys.executable,'-B','-m','unittest','discover','-s',str(v5),'-p','test_*.py'],check=True,cwd=HERE)
    run(v6/'generate_v6_controls.py','verify-data')
    subprocess.run([sys.executable,'-B','-m','unittest','discover','-s',str(v6),'-p','test_*.py'],check=True,cwd=HERE)
    with TemporaryDirectory(prefix='b2r-legacy-data-') as d:
        t=Path(d).resolve(strict=True)
        run(v7/'prepare_fixture_manifest.py','--selected-source-only','--out',t/'fixture-input')
        run(v7/'mutate.py','--scope','fixture','--manifest',t/'fixture-input/manifest.json','--out',t/'fixture-mutations')
        check_v7_summary(t/'fixture-mutations/summary.json',6,'fixture')
        full=None
        if a.archived_input_dir is not None:
            full=data_only_manifest(a.archived_input_dir,t/'original-context/selected-data-only-manifest.json')
        elif a.full_manifest is not None:
            full=a.full_manifest.resolve(strict=True)
            m=original.read_json(full.read_bytes())
            p,source=original.pins()
            original.verify_workspace(m['workspace_root'],source,p)
        if full is not None:
            run(v6/'generate_v6_controls.py','verify-data','--manifest',full)
            run(v6/'generate_v6_controls.py','prepare','--manifest',full,'--out',t/'v6-prepared-context')
            run(v7/'mutate.py','--scope','original','--manifest',full,'--out',t/'original-mutations')
            check_v7_summary(t/'original-mutations/summary.json',2,'original')
    print(json.dumps({'status':'offline exact historical mutation byte checks passed',
                      'v5_cases':16,'v6_cases':10,'v7_fixture_cases':6,
                      'v7_original_cases':2 if full else 0,
                      'v7_original_cases_not_checked':0 if full else 2,
                      'total_checked':34 if full else 32,
                      'native_or_rust_executed':False},sort_keys=True))


if __name__=='__main__':
    main()
