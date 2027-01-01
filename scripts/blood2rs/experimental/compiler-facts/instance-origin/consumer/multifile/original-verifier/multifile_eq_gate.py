"""Exact observed authored Eq trait operations; no new body semantics inferred."""
import baseline_core as b,collections
need=b.need
T_MODE='switchblade.origin multi-file view mode exact inputs'
def one(rows,label):
 z=list(rows);need(len(z)==1,'missing/ambiguous '+label);return z[0]
def witnessed_equality(q,parser,source,sites,checked,call_ops,assert_ops,extras):
 egs=q['evidence_graphs'];need(len(egs)==2 and [g['phase']for g in egs]==['typed','checked'] and all(g['caller']==T_MODE for g in egs)and b.eq(egs[0]['rows'],egs[1]['rows']),'actual typed/checked Eq evidence differs')
 graph=egs[1]['rows'];need([z['id']for z in graph]==list(range(306)),'actual dense Eq evidence differs')
 es={x['id']:x for x in parser['expressions']};used=set();results=[];refs={x['name']:x for x in q['references']if x['caller']==T_MODE and x['provenance']=='typed_slot'}
 anchors={'std.Eq':('trait','std/num.blood',8577,8697,7),'switchblade.Eq_for_ViewMode':('impl','app/app_types.blood',115,148,5),'std.Eq_for_Option':('impl','std/option.blood',495,933,6)}
 srcproof={}
 for name,(kind,f,l,r,slot)in anchors.items():
  x=refs[name];need((x['kind'],x['file'],x['start'],x['end'],x['slot'],x['status'])==(kind,f,l,r,slot,'item_anchor'),'actual Eq source anchor differs')
  raw=source(f)[l:r]
  if name=='std.Eq':need(b'pub trait Eq' in raw and b'fn eq(a: Self, b: Self) -> bool;' in raw and b'@deriver(std.meta.derive_eq)' in raw,'actual Eq trait source differs')
  elif name=='std.Eq_for_Option':need(b'impl<T: std.Eq> std.Eq for Option<T>' in raw and b'std.Eq.eq(av, bv)' in raw and b'needs'not in raw and b'fails'not in raw,'actual Option Eq source differs')
  else:need(raw.startswith(b'@derive(Eq, Copy)\n'),'actual ViewMode derive marker differs')
  srcproof[name]={'actual_reference':x,'source_sha256':b.sha(raw)}
 def evcheck(eid,name,slot,args,inner):
  need(b.uint(eid,len(graph))and eid not in used,'actual Eq evidence missing/reused');used.add(eid);r=graph[eid];p=r['path']
  need(r['kind']=='impl' and r['parameter']is r['bound']is None and r['type_args']==args and r['inner']==inner and p['slots']==[slot] and p['forwarded']is False and p['status']=='exact'and len(p['hops'])==1,'actual Eq evidence path differs')
  h=p['hops'][0];need(h['name']==name and h['kind']=='impl' and b.hash64(h['sig_hash'])and b.uint(h['id_hi'])and b.uint(h['id_lo'])and h['foreign']is h['capability']is None,'actual Eq impl identity differs');return h
 for row in extras:
  need(row['caller']==T_MODE and row['callee']=='std.Eq.eq' and row['callee_kind']=='trait_op' and row['trait_name']==row['definition']=='std.Eq' and row['slot']==7 and row['member']==0 and row['intrinsic']is None and row['status']=='exact'and row['ty']=='bool'and row['fails']is None and len(row['args'])==2 and len(row['evidence'])==1,'unexpected actual trait operation')
  sx=one((e for e in es.values()if e['kind']=='binary'and e['text']=='=='and(e['start'],e['end'])==(row['start'],row['end'])),'actual Eq binary source')
  left,right=[es[k]for k in sx['children']];s=one((v for v in sites if v['test']==T_MODE and v['source_span']==[left['start'],left['end']]),'actual Eq authored direct result')
  direct=call_ops[(T_MODE,*s['source_span'],s['name'])];a0,a1=row['args'];want='switchblade.ViewMode' if s['name'].endswith('parse_mode_arg') else 'std.Option<switchblade.ViewMode>'
  need(row['type_args']==[want] and all(a['ty']==want and a['mode']=='view' and b.uint(a['temp']) and a['release']is None and a['changes']==0 and a['transient']is True and a['lent']is False for a in (a0,a1))and a0['temp']==direct['result_temp'],'actual Eq operand types/temp/ownership differs')
  rhs=one((v for v in checked.values()if v['caller']==T_MODE and v['result_temp']==a1['temp']and v['kind']=='make_enum'and v['ty']==want and(v['start'],v['end'])==(right['start'],right['end'])),'actual Eq rhs enum')
  ass=assert_ops[(T_MODE,*s['actual_assert_span'])];need(ass['args'][0]['temp']==row['result_temp']and ass['args'][0]['ty']=='bool','actual Eq result not assertion')
  ev=row['evidence'][0]
  if want=='switchblade.ViewMode':
   need(ev['definition']=='switchblade.Eq_for_ViewMode' and ev['slot_path']==[5] and ev['type_args']==ev['inner']==[],'actual ViewMode Eq witness differs')
   hop=evcheck(ev['id'],ev['definition'],5,[],[]);nested=None
  else:
   need(ev['definition']=='std.Eq_for_Option'and ev['slot_path']==[6]and ev['type_args']==['switchblade.ViewMode']and len(ev['inner'])==1,'actual Option Eq evidence differs')
   hop=evcheck(ev['id'],ev['definition'],6,['switchblade.ViewMode'],ev['inner']);nested=evcheck(ev['inner'][0],'switchblade.Eq_for_ViewMode',5,[],[])
  results.append({'op':row['op'],'span':[sx['start'],sx['end']],'input_call':s['name'],'type':want,'actual_evidence':hop,'nested':nested,'rhs_member':rhs['member'],'assert_op':ass['op']})
 need(len(results)==208 and collections.Counter(x['type']for x in results)=={'switchblade.ViewMode':110,'std.Option<switchblade.ViewMode>':98}and used==set(range(len(graph))),'actual complete Eq/evidence coverage differs')
 return {'actual_checked_trait_eq_rows':len(results),'actual_evidence_rows':len(graph),'actual_source_anchors':srcproof,'actual_nested_evidence':results,'new_generated_body_not_exported':True}
