"""Exact pure original-source authored test construction from reviewed case table."""
import json
import baseline_core as b
need=b.need
def test_source(defaults,cases):
    raw=bytearray(b'namespace switchblade\n');sites=[];testnames=[]
    for page,vals in [(None,defaults)]+[(c['page'],c['expected_after'])for c in cases]:
        name='origin CLI default initializes every field'if page is None else 'origin CLI onboarding all fields page '+str(page);testnames.append(name)
        raw.extend(b'\ntest '+json.dumps(name).encode()+b' {\n    let opts = CliOptions {}\n')
        if page is not None:
            ch=f'cli_open_onboarding(mut opts, {page}u64)'.encode();pos=len(raw)+4;raw.extend(b'    '+ch+b'\n');sites.append({'test':name,'kind':'root_mut_call','actual_source_span':[pos,pos+len(ch)],'page':page})
        for field,x in vals.items():
            k=x['type'];v=x['value'];op=x['default_kind']
            if k=='bool':expr=f'opts.{field} == {str(v).lower()}'
            elif k=='str':expr=f'opts.{field} == {json.dumps(v,ensure_ascii=False)}'
            elif k=='u64':expr=f'opts.{field} == {v}u64'
            elif k=='std.Vec<str>':need(v==[],'unsupported expected nonempty Vec');expr=f'opts.{field}.len() == 0'
            elif k.startswith('std.Option<'):need(v=='None','unsupported expected Option payload');expr=f'opts.{field} is .None'
            else:need(k.startswith('switchblade.')and op=='make_enum','unsupported expected nominal type');expr=f'opts.{field} is {k.removeprefix("switchblade.")}.{v}'
            pos=len(raw)+4;row=('assert '+expr).encode();raw.extend(b'    '+row+b'\n');sites.append({'test':name,'kind':'assertion','expected_field':field,'expected':x,'actual_source_span':[pos,pos+len(row)]})
        raw.extend(b'}\n')
    need(sum(s['kind']=='assertion'for s in sites)==265 and sum(s['kind']=='root_mut_call'for s in sites)==4,'authored test counts differ')
    return bytes(raw),sites,testnames

