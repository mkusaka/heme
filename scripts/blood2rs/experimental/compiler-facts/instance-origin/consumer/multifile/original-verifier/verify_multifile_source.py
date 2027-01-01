"""Independent source-only original multi-file pure fixture review."""
from pathlib import Path
import argparse,hashlib,json,subprocess,re
import baseline_core as b
need=b.need
SW='2398cb866bc79787ecbebb255540b96c3591e1c4'
TEST='app/multifile_probe_tests.blood'
EXPECTED={'app/app_types.blood':('src/app/app_types.blood',[('switchblade.ViewMode',115,577)]),
          'app/panel_card.blood':('src/app/panel_card.blood',[('switchblade.PanelCard',405,797)]),
          'app/control.blood':('src/control/control.blood',[('switchblade.ViewMode.parse',3680,5915)]),
          'app/cli_args.blood':('src/cli_args.blood',[('switchblade.parse_mode_arg',4351,4436),('switchblade.proof_card',21455,21733)])}
def git(a,repo,*args):
    need(b.sha_file(a.git)==a.git_sha,'exact source Git changed')
    # Trusted Git read-only blob/tree retrieval; no lazy fetch, config or hooks
    # from user's home; source repositories already pinned in the workspace.
    env={'PATH':'/usr/bin:/bin','LC_ALL':'C','HOME':str(a.git.parent),'GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null','GIT_NO_LAZY_FETCH':'1','GIT_NO_REPLACE_OBJECTS':'1','GIT_ALLOW_PROTOCOL':'file','GIT_TERMINAL_PROMPT':'0'}
    p=subprocess.run([str(a.git),'-C',str(repo),*args],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env,check=True)
    return p.stdout
def q(s):return json.dumps(s,ensure_ascii=False)
def body(surface,name):
    ds=[x for x in surface['declarations']if x['canonical']==name]
    need(len(ds)==1 and ds[0]['root']is not None,'exact original Surface root absent')
    es={e['id']:e for e in surface['expressions']};pats={p['id']:p for p in surface['patterns']}
    d=ds[0];e=es[d['root']]
    need(e['kind']=='block'and not e['children'] and e['tail']is not None,'unsupported original selected root')
    return es[e['tail']],es,pats
def aliases(s,actual):
    r,e,p=body(s,'switchblade.ViewMode.parse');need(r['kind']=='match' and len(r['children'])==1,'actual ViewMode.parse match missing')
    need(actual[e[r['children'][0]]['start']:e[r['children'][0]]['end']]==b'std.text.lower(std.text.trim(raw))','actual input trim/lower semantics changed')
    def pat(x):
        if x['kind']=='or':
            out=[]
            for i in x['children']:out.extend(pat(p[i]))
            return out
        need(x['kind']=='lit' and x['text'].startswith('"')and actual[x['start']:x['end']].decode()==x['text'],'actual string alias source differs')
        return [json.loads(x['text'])]
    out={}
    for j,a in enumerate(r['arms']):
        need(a['guard']is None,'unsupported actual alias guard');q0=p[a['pat']];z=e[a['body']]
        if q0['kind']=='wildcard':
            need(j==len(r['arms'])-1 and z['kind']=='variant'and z['name']=='None','actual original default mismatch');continue
        need(z['kind']=='call' and len(z['children'])==2 and e[z['children'][0]]['kind']=='variant'and e[z['children'][0]]['name']=='Some','actual alias return Option.Some missing')
        v=e[z['children'][1]];need(v['kind']=='field' and len(v['children'])==1 and e[v['children'][0]]['kind']=='path' and e[v['children'][0]]['name']=='ViewMode','actual original nominal result mismatch')
        for name in pat(q0):need(name not in out,'actual original duplicate alias');out[name]=v['name']
    need(len(out)==90 and len(set(out.values()))==30,'actual ViewMode original aliases/variant count differs')
    return out
def card_map(s,actual):
    r,e,p=body(s,'switchblade.proof_card');need(r['kind']=='match'and len(r['arms'])==3,'actual proof_card original match differs')
    out={}
    for j,a in enumerate(r['arms']):
        need(a['guard']is None,'unexpected original guard');p0=p[a['pat']];z=e[a['body']]
        if p0['kind']=='wildcard':
            need(j==2 and actual[z['start']:z['end']]==b'PanelCard.None','actual proof_card fallback differs');continue
        need(p0['kind']=='lit' and z['kind']=='construct' and len(z['children'])==1 and actual[e[z['children'][0]]['start']:e[z['children'][0]]['end']]==b'PanelCard.AxPrimer','actual positive card shape differs')
        fields={x['name']:e[x['value']]for x in z['fields']}
        need(set(fields)=={'copied','emoji','window_mgmt'},'actual card fields differ')
        need(all(x['kind']=='lit'for x in fields.values()),'unexpected computed original card value')
        out[json.loads(p0['text'])]=[json.loads(actual[fields[k]['start']:fields[k]['end']])for k in ('copied','emoji','window_mgmt')]
    return out
def expected_tests(card,views):
    src=bytearray(b'namespace switchblade\n\ntest "origin multi-file proof card exact inputs" {\n')
    expected=[]
    def one(name,args,predicate):
        start=len(src)+len(b'    assert ');call=(name+'('+q(args)+')').encode()
        src.extend(b'    assert '+call+predicate.encode()+b'\n');expected.append({'name':'switchblade.'+name,'source_span':[start,start+len(call)],'literal':args,'assertion_end':len(src)-1})
    for v,(copied,emoji,win)in card['positive'].items():one('proof_card',v,f' is PanelCard.AxPrimer {{ copied: {q(copied)}, emoji: {str(emoji).lower()}, window_mgmt: {str(win).lower()} }}')
    for v in card['negative']:one('proof_card',v,' is PanelCard.None')
    src.extend(b'}\n\ntest "origin multi-file view mode exact inputs" {\n')
    for v,n in (views['original_aliases']|views['case_and_ascii_trim']).items():
        one('parse_mode_arg',v,' == ViewMode.'+n);one('ViewMode.parse',v,' == Option<ViewMode>.Some(ViewMode.'+n+')')
    for v in views['negative']:
        one('parse_mode_arg',v,' == ViewMode.Root');one('ViewMode.parse',v,' is .None')
    src.extend(b'}\n')
    return bytes(src),expected
def main():
    a=argparse.ArgumentParser()
    for k in ('prepared','root','switchblade','blood','git','control-surface','cli-surface','card-cases','view-cases','out'):a.add_argument('--'+k,type=Path,required=True)
    for k in ('prepared-sha','git-sha','control-surface-sha','cli-surface-sha','card-cases-sha','view-cases-sha'):a.add_argument('--'+k,required=True)
    x=a.parse_args();m=b.decode(b.pinned(x.prepared,x.prepared_sha));root=x.root
    need(m['schema']==1 and m['switchblade_revision']==SW and m['blood_revision']==b.COMPILER and m['source_only'] is True and m['compiler_executed']is m['host_executed']is False and m['workspace_sha256']==b.workspace_digest(root),'prepared exact source-only receipt differs')
    files=m['all_source_files'];need(len(files)==688 and len([f for f in files if f.startswith('std/')])==681 and set(m['selected_originals'])==set(EXPECTED),'prepared exact file scope differs')
    for f,h in files.items():b.pinned(root/b.u(f),h)
    need(git(x,x.switchblade,'rev-parse','HEAD').decode().strip()==SW and git(x,x.blood,'rev-parse','HEAD').decode().strip()==b.COMPILER,'official original Git pins differ')
    actual={}
    for f,(original,ranges)in EXPECTED.items():
        row=m['selected_originals'][f];raw=git(x,x.switchblade,'cat-file','blob',SW+':'+original);actual[original]=raw
        need(row['original']==original and row['original_sha256']==b.sha(raw)and [(z[0],z[1],z[2])for z in row['exact_ranges']]==ranges,'official original selected range receipt differs')
        first=row['namespace_prefix_end'];need(b.sha(raw[:first])==row['namespace_prefix_sha256']and raw[:first].endswith(b'namespace switchblade\n'),'official original namespace prefix differs')
        masked=bytearray(c if c in (10,13)else 32 for c in raw);masked[:first]=raw[:first]
        for n,l,r,h in row['exact_ranges']:need(b.sha(raw[l:r])==h,'exact original selected declaration bytes differ '+n);masked[l:r]=raw[l:r]
        need(bytes(masked)==b.pinned(root/f,row['masked_sha256']),'staged source changed beyond coordinate-preserving mask')
    std={}
    for v in git(x,x.blood,'ls-tree','-r','--full-tree','-z',b.COMPILER,'--','std').split(b'\0'):
        if not v:continue
        meta,n=v.split(b'\t',1);mode,kind,oid=meta.split(b' ');name=n.decode()
        if not name.endswith('.blood'):continue
        need(kind==b'blob'and mode in (b'100644',b'100755')and name in files,'official std file identity differs')
        raw=b.pinned(root/name,files[name]);need(hashlib.sha1(b'blob '+str(len(raw)).encode()+b'\0'+raw).hexdigest().encode()==oid,'official std Git blob differs '+name);std[name]=files[name]
    need(set(std)=={f for f in files if f.startswith('std/')}and len(std)==681,'exact official std source set differs')
    need(b.pinned(root/'app/package.blood',files['app/package.blood'])==b'Package { name: "switchblade", version: "0.1.0" }\n'and b.pinned(root/'workspace.blood',files['workspace.blood'])==b'Workspace { toolchain: "0.0.28", members: ["std", "app"] }\n','synthetic source manifests differ')
    control=b.decode(b.pinned(x.control_surface,x.control_surface_sha));cli=b.decode(b.pinned(x.cli_surface,x.cli_surface_sha))
    need(control['source_sha256']==b.sha(actual['src/control/control.blood'])and cli['source_sha256']==b.sha(actual['src/cli_args.blood']),'actual original parser source pins differ')
    amap=aliases(control,actual['src/control/control.blood']);cmap=card_map(cli,actual['src/cli_args.blood'])
    wrapper,e,_=body(cli,'switchblade.parse_mode_arg');need(wrapper['kind']=='default'and [actual['src/cli_args.blood'][e[z]['start']:e[z]['end']]for z in wrapper['children']]==[b'ViewMode.parse(v)',b'ViewMode.Root'],'original parse_mode_arg default wrapper changed')
    cc=b.decode(b.pinned(x.card_cases,x.card_cases_sha));vc=b.decode(b.pinned(x.view_cases,x.view_cases_sha))
    need(cc['positive']==cmap and len(cc['negative'])==14 and len(set(cc['negative']))==14 and not set(cc['negative'])&set(cmap),'authored card input/case map differs')
    need(vc['original_aliases']==amap and len(vc['case_and_ascii_trim'])==8 and len(vc['negative'])==12 and len(set(vc['negative']))==12,'authored view mode alias set differs')
    for v,n in vc['case_and_ascii_trim'].items():need(v.isascii() and amap.get(v.strip(' \t\r\n\v\f').lower())==n,'explicit ASCII trim/lower case differs')
    for v in vc['negative']:
        # Only confirm source case lookup expected for these explicit negative
        # inputs, never claim Python implements the compiler's Unicode casing.
        need(v.strip(' \t\r\n\v\f').lower()not in amap,'authored negative collides with original alias')
    test,expected=expected_tests(cc,vc)
    need(b.sha(test)==m['synthetic_tests_sha256']==files[TEST]and test==b.pinned(root/TEST,files[TEST])and len(expected)==236,'exact authored synthetic paired test corpus differs')
    for z in expected:need(test[slice(*z['source_span'])].decode().startswith(z['name'].removeprefix('switchblade.')+'('),'actual authored call span inconsistent')
    out={'schema':'r3b-multi-file-source-only-independent-review-v1','prepared_sha256':x.prepared_sha,'workspace_sha256':m['workspace_sha256'],'official_source_revisions':{'Switchblade':SW,'Blood':b.COMPILER},'exact_selected_originals':m['selected_originals'],'exact_original_std_git_blobs':len(std),'exact_staged_source_files':len(files),'actual_prior_control_surface_sha256':x.control_surface_sha,'actual_prior_cli_surface_sha256':x.cli_surface_sha,'exact_actual_viewmode_original_aliases':len(amap),'exact_actual_viewmode_variant_cases':len(set(amap.values())),'exact_original_proof_card_cases':cmap,'authored_card_case_count':16,'authored_view_input_count':110,'authored_assertion_count':len(expected),'synthetic_test_sha256':b.sha(test),'expected_actual_authored_call_sites':expected,'test_expected_runtime_results_proven':False,'compiler_test_or_app_executed_by_gate':False,'host_executed':False}
    print('independent source-only multifile fixture',b.write(x.out,out),len(expected))
if __name__=='__main__':main()
