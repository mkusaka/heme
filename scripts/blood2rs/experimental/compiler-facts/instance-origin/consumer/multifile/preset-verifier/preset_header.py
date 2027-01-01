"""Exact source and packed Type/header comparison."""
import baseline_core as b
import r3b_wire as wire
need=b.need
def header(c,d,s,src,refs,owners,kind,params,ret,want_budget):
    need(c['kind']==d['kind']==kind and c['generic_count']==d['generic_count']==0 and not c['generics']and not c['needs']and not c['fails'] and not c['from_rows']and not c['function_defaults']and d['has_needs'] is d['has_fails'] is d['has_contracts'] is False and d['root'] is not None,'unreviewed target source/Contract header')
    need(c['has_requires'] in (None,False) and c['forwards_fails'] in (None,False) and c['intrinsic'] is None and c['foreign'] is None and c['capability'] is None,'unreviewed target effects/foreign binding')
    w=wire.Wire(bytes.fromhex(c['types_hex']));types=w.types();w.finish()
    need(b.sha(bytes.fromhex(c['types_hex']))==c['types_sha256'] and len(types)==c['type_count'],'actual complete Type Pack identity differs')
    ts={x['id']:x for x in s['types']};es={x['id']:x for x in s['expressions']};slots={x['slot']:x for x in refs if x['provenance']=='contract_slot'}
    need(len(slots)==len([x for x in refs if x['provenance']=='contract_slot']),'duplicate actual Contract slot')
    used=set();rs=set()
    def ty(ti,si,depth=0):
        need(depth<32 and b.uint(ti,len(types))and si in ts,'actual type arena pointer invalid');used.add(ti);p=types[ti];z=ts[si];spell=src[z['start']:z['end']].decode();kind=p['kind']
        if kind=='int':
            value=('i'if p['signed']else'u')+str(p['bits']);need(z['kind']=='path'and z['name']==value and spell==value and z['children']==[],'actual source integer differs raw Type')
        elif kind in ('str','bool'):
            value=kind;need(z['kind']=='path'and z['name']==value and spell==value and z['children']==[],'actual primitive Type source differs')
        elif kind=='named':
            need(p['slot']['forwarded'] is False and len(p['slot']['slots'])==1 and p['slot']['slots'][0] in slots and z['kind']=='path'and len(p['args'])==len(z['children']),'actual named Type slot/args differ')
            sl=p['slot']['slots'][0];rs.add(sl);ref=slots[sl];name=ref['name']
            need(ref['status']=='item_anchor'and ref['kind']=='enum'and z['name']in (name,name.rsplit('.',1)[-1]),'actual named Type anchor differs')
            if name in owners:
                o=owners[name];need((o['file'],o['start'],o['end'],o['kind'])==(ref['file'],ref['start'],ref['end'],ref['kind']),'actual named Type source owner differs')
            else:need(name=='std.Option'and ref['file']=='std/option.blood','unsupported external Type anchor')
            args=[ty(t,j,depth+1)for t,j in zip(p['args'],z['children'])];value=name+('<'+','.join(args)+'>'if args else '')
            need(spell==z['name']if not args else spell.startswith(z['name']+'<')and spell.endswith('>'),'actual source named Type span differs')
        elif kind=='tuple':
            need(z['kind']=='tuple'and len(p['items'])==len(z['children']),'actual tuple Type children differ')
            value='('+', '.join(ty(t,j,depth+1)for t,j in zip(p['items'],z['children']))+')';need(value==spell,'actual tuple Type source differs')
        elif kind=='array':
            need(z['kind']=='array'and len(z['children'])==1 and z['size']==p['length'],'actual fixed array source Type size differs');value='['+ty(p['elem'],z['children'][0],depth+1)+'; '+str(p['length'])+']';need(value==spell,'actual fixed array source Type differs')
        else:raise ValueError('unreviewed exact Type node '+kind)
        return value
    if kind=='const':
        need(not c['params']and not d['params']and c['result'] is None and c['values']==[] and not c['fields']and not c['variants']and d['ret']is not None,'actual const header projection differs')
        # Contract does not project const result or values. Decode entire
        # actual packed Type pool and independently bind the root op below.
        need(ty(len(types)-1,d['ret'])==ret,'actual const declared Type differs')
    else:
        need(len(c['params'])==len(d['params'])==len(params)and c['result']is not None,'actual fn signature shape differs')
        for x,y,(name,mode,expect)in zip(c['params'],d['params'],params):
            need(y['name']==name and x['mode']==y['mode']==mode and y['default_value']is None and x['ty']['spell']==ty(x['ty']['id'],y['ty'])==expect,'actual exact parameter declaration/type differs')
        need(c['result']['spell']==ty(c['result']['id'],d['ret'])==ret,'actual exact result declaration/type differs')
    need(used==set(range(len(types)))and rs==set(slots),'actual Type pool and Contract slot coverage incomplete')
    budget=None
    if want_budget:
        need(c['budget']=={'copies':None,'allocs':0,'steps':None,'runtime':False}and d['attrs']==['budget']and len(d['budget_args'])==1 and d['budget_args'][0]['key']=='max_heap_allocs','actual source/Contract allocation budget differs')
        p=es[d['budget_args'][0]['value']];need(p['kind']=='lit'and p['text']=='0'and src[p['start']:p['end']]==b'0','actual source budget literal differs');budget={'actual_source_literal_expr_id':p['id'],'actual_source_span':[p['start'],p['end']],'actual_compiler_contract':c['budget'],'not_dynamic_measurement':True}
    else:need(not d['attrs']and not d['budget_args']and c['budget']is None,'unexpected actual target attributes/budget')
    return {'actual_packed_types':types,'actual_type_pool_sha256':c['types_sha256'],'source_Type_pool_fully_matched':True,'expected_source_params':params,'expected_return_or_const_type':ret,'actual_static_budget':budget}
