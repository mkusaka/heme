"""Reconstruct the two exact original-source preset fixtures, source only.

The pinned actual source plans contain metadata/byte-range hashes and authored
test-site order, not source blobs. Read original source directly from the
existing pinned Git tree. The only authored literal spelling correction is
JSON form-feed \f -> Blood \x0c, same U+000C input bytes. No compiler/test run.
"""
from pathlib import Path
import argparse,hashlib,json,sys
import baseline_core as b
import run_preset_actual as run
from trusted_git import git
need=b.need
SW='2398cb866bc79787ecbebb255540b96c3591e1c4'
def literal(x):
    # All supplied test inputs are ASCII and have no literal backslashes.
    need(type(x)is str and x.isascii() and '\\' not in x and '$' not in x,'unreviewed authored string case')
    q=json.dumps(x,ensure_ascii=False);return q.replace(r'\f',r'\x0c')
def authored(kind,sp,m,c):
    sites=m.get('expected_authored_sites',m.get('expected_authored_call_sites'));src=bytearray(b'namespace switchblade\n');seen=[]
    names=list(sp['tests']);groups=(sites[:sp['tests'][names[0]]],sites[sp['tests'][names[0]]:])
    aliases={**c['original_aliases'],**c['case_and_ascii_trim']};misses=set(c['negative']);got_inputs={};got_num={};got_names={}
    for name,rows in zip(names,groups):
        src.extend(b'\ntest '+json.dumps(name.removeprefix('switchblade.')).encode()+b' {\n')
        for p in rows:
            expected=p['expected'];n=p['callee'];v=expected.get('variant')
            if 'input' in expected:
                a=expected['input'];need(a not in got_inputs and (a in misses if v is None else aliases[a]==v),'exact shared input case differs')
                got_inputs[a]=v;short=n.removeprefix('switchblade.');call=short+'('+literal(a)+')'
                if v is None:tail=' is .None'
                else:tail=' is .Some('+('p'if kind=='glass'else'a')+') && '+('p is GlassPreset.'if kind=='glass'else'a is AccentPreset.')+v
            elif kind=='glass':
                need(n=='switchblade.glass_preset_id' and v not in got_num and c['preset_ids'][v]==expected['id'],'exact shared glass numeric case differs')
                got_num[v]=expected['id'];call='glass_preset_id(GlassPreset.'+v+')';tail=' == '+str(expected['id'])+'u64'
            elif 'index'in expected:
                i=str(expected['index']);need(n=='switchblade.AccentPreset.from_ix'and i not in got_num and c['direct_from_ix'][i]==v,'exact shared accent numeric case differs')
                got_num[i]=v;call='AccentPreset.from_ix('+i+'u64)';tail=' is AccentPreset.'+v
            else:
                need(n=='switchblade.AccentPreset.name'and v not in got_names and c['direct_names'][v]==expected['name'],'exact shared accent name case differs')
                got_names[v]=expected['name'];call='AccentPreset.'+v+'.name()';tail=' == '+literal(expected['name'])
            lo=len(src)+len(b'    assert ');value=call.encode();src.extend(b'    assert '+value+tail.encode()+b'\n')
            row={'callee':n,'actual_source_call_span':[lo,lo+len(value)],'assert_span':[lo-len(b'assert '),len(src)-1],'expected':expected}
            need(b.eq(row,p),'reconstructed exact authored source span differs');seen.append(row)
        src.extend(b'}\n')
    need(got_inputs=={**aliases,**{x:None for x in misses}}and got_num==c['preset_ids'if kind=='glass'else'direct_from_ix']and (not got_names if kind=='glass'else got_names==c['direct_names'])and len(seen)==sp['assertions'] and b.eq(seen,sites),'exact complete shared cases differ')
    return bytes(src)
def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('kind',choices=run.SPECS)
    for n in ('switchblade','blood-source','git','out'):ap.add_argument('--'+n,type=Path,required=True)
    ap.add_argument('--git-sha',required=True);a=ap.parse_args();p=Path(__file__).resolve().parent/'plans'/a.kind;sp=run.SPECS[a.kind]
    manifest=b.pinned(p/'source-prepared.json',sp['plan_sha']);m=b.decode(manifest);cases_raw=b.pinned(p/sp['case_file'],sp['cases_sha']);c=b.decode(cases_raw)
    need(a.git_sha==run.GIT and all(q.is_absolute()and q.resolve(strict=True)==q and q.is_dir()for q in (a.switchblade,a.blood_source))and git(a,a.switchblade,'rev-parse','HEAD').decode().strip()==SW and git(a,a.blood_source,'rev-parse','HEAD').decode().strip()==b.COMPILER and m['Switchblade']==SW and m['Blood']==b.COMPILER and m['source_only']is True,'exact original checked-out Git identities differ')
    glass=a.kind=='glass';origfile='src/ui/glass.blood'if glass else'src/ui/theme_tables.blood';src=git(a,a.switchblade,'cat-file','blob',SW+':'+origfile)
    need(b.sha(src)==m['original_source_sha256'if glass else'actual_original_source_sha256'],'exact original source tree blob differs')
    end=m['actual_namespace_prefix_end'if glass else'exact_original_namespace_prefix_end']
    need(b.sha(src[:end])==m['actual_namespace_prefix_sha256'if glass else'exact_original_namespace_prefix_sha256'],'exact original namespace prefix differs')
    mask=bytearray(x if x in (10,13)else 32 for x in src);mask[:end]=src[:end];prev=end
    if glass:ranges=[(r['start'],r['end'],r['sha256'])for r in m['exact_source_ranges']]
    else:ranges=[(*r['actual_anchor'],r['sha256'])for r in m['exact_original_declarations']]
    for lo,hi,h in sorted(ranges):
        need(prev<=lo<hi<=len(src)and b.sha(src[lo:hi])==h,'exact preserved original declaration range differs');mask[lo:hi]=src[lo:hi];prev=hi
    fixture={sp['files'][0]:bytes(mask),sp['files'][1]:authored(a.kind,sp,m,c),'workspace.blood':b'Workspace { toolchain: "0.0.28", members: ["std", "app"] }\n','app/package.blood':b'Package { name: "switchblade", version: "0.1.0" }\n'}
    need(b.sha(fixture[sp['files'][1]])==m['authored_test_sha256'],'exact corrected authored test source differs')
    actual={f:b.sha(v)for f,v in fixture.items()}
    # Verify the complete pinned std Git tree, but do not duplicate std
    # source files here; the optional runner stages exact supplied files.
    for row in git(a,a.blood_source,'ls-tree','-r','--full-tree','-z',b.COMPILER,'--','std').split(b'\0'):
        if not row:continue
        meta,n=row.split(b'\t',1);mode,kind,oid=meta.split();f=n.decode()
        if not f.endswith('.blood'):continue
        need(mode in (b'100644',b'100755')and kind==b'blob'and f.startswith('std/')and f not in actual,'pinned std Git tree source identity differs')
        raw=b.pinned(a.blood_source/b.u(f),m['all_source_files'][f]);need(hashlib.sha1(b'blob '+str(len(raw)).encode()+b'\0'+raw).hexdigest().encode()==oid,'exact original std source Git blob differs')
        actual[f]=b.sha(raw)
    need(actual==m['all_source_files'] and len(actual)==685 and b.cj(actual)==sp['workspace'],'entire exact prospective source workspace differs')
    o=a.out;need(o.is_absolute()and o.parent.resolve(strict=True)==o.parent and not o.exists() and not o.is_symlink() and not o.is_relative_to(a.switchblade)and not o.is_relative_to(a.blood_source),'fresh own source-only output required');o.mkdir(mode=0o700)
    for f,v in fixture.items():
        z=o/'authored-source'/f;z.parent.mkdir(parents=True,exist_ok=True)
        with z.open('xb')as out:out.write(v)
    (o/'source-prepared.json').write_bytes(manifest);(o/sp['case_file']).write_bytes(cases_raw)
    print('source-only exact original fixture',a.kind,sp['plan_sha'],sp['workspace'],sp['assertions'],'no compiler/test')
if __name__=='__main__':
    try:main()
    except (ValueError,KeyError,TypeError,IndexError,AssertionError,OSError)as exc:print('REFUSED:',exc,file=sys.stderr);raise SystemExit(2)
