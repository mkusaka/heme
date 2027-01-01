"""Exact owned normal tables and JSONL parser; no silent omissions."""
import baseline_core as b
need=b.need
def one(xs,label):
    xs=list(xs);need(len(xs)==1,'missing or ambiguous exact '+label);return xs[0]
def owned(q,target):
    z={k:v for k,v in q.items() if not isinstance(v,list)}
    for k in ('expressions','conditions','declarations','references','checked_bodies','access_body_kinds','calls','bodies','contracts','open_template_proofs','evidence_graphs','provide_checks','place_graphs'):
        z[k]=[v for v in q[k] if v.get('caller')==target]
    z['value_checked_bodies']=[v for v in q['value_checked_bodies'] if v==target]
    for k in ('fallible_terms','closure_graphs','closure_makes','spliced_call_sites'):
        z[k]=[v for v in q[k] if v['origin']['caller']==target]
    need(set(z)==set(q),'unknown actual tables: no silent omission')
    return z
TABLES={'version','schema','schema_revision','compiler_sha','source_file','source_sha256','expressions','conditions','declarations','references','checked_bodies','value_checked_bodies','access_body_kinds','calls','bodies','contracts','fallible_terms','closure_graphs','closure_makes','spliced_call_sites','open_template_proofs','evidence_graphs','provide_checks','place_graphs'}
def parse(raw,source):
    rows={};order=[]
    for ln in raw.splitlines(keepends=True):
        need(ln.endswith(b'\n'),'partial actual ordinary compiler record')
        q=b.decode(ln);need(type(q)is dict and set(q)=={'kind','report'} and q['kind']in ('facts','syntax'),'actual ordinary JSONL schema')
        r=q['report'];k=q['kind'];f=r['source_file']if k=='facts'else r['file'];b.u(f)
        need((f,k)not in rows and (len(order)%2==0 if k=='facts'else len(order)%2==1 and order[-1]==(f,'facts')),'actual facts/syntax pair order')
        src=source(f);need(r['source_sha256']==b.sha(src),'actual report source identity differs')
        if k=='facts':need(set(r)==TABLES and type(r['schema'])is int and r['schema']==2 and r['compiler_sha']==b.COMPILER,'actual ordinary table schema differs')
        else:need(r['version']==1 and r['source_bytes']==len(src),'actual combined Surface source identity')
        rows[(f,k)]=r;order.append((f,k))
    need(order and len(order)%2==0,'actual ordinary JSONL incomplete')
    return rows,order

def source_anchor(s,d,start,end):
    need(d['end']==end and start<=d['start']<end<=len(s),'source/Surface owner span mismatch')
    if start!=d['start']:
        docs=[x.strip()for x in s[start:d['start']].decode().splitlines()if x.strip()]
        need(docs==[x.strip()for x in d['doc_lines']if x.strip()],'doc prefix is not actual Surface doc lines')
    return {'actual_item_anchor':[start,end],'actual_surface_span':[d['start'],d['end']],'source_item_sha256':b.sha(s[start:end])}

def project_args(a):
    return [{k:x[k]for k in ('ty','mode','use_id','temp','place','local')}for x in a]
