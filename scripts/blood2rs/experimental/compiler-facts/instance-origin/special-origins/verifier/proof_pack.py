"""Exact source-ordered Pack reconstruction of retained proof suffixes."""
import hashlib
from exact_facts_offsets import need
import r3b_wire as wire

def sha(raw):return hashlib.sha256(raw).hexdigest()
def opt(x,f):return b'\0' if x is None else b'\1'+f(x)
def string(x,v):
    need(type(x) is str,'invalid packed string')
    z=x.encode('utf8');return v.vi(len(z))+z

def pack_capture(c,v):
    if c is None:return b'\0'
    for k in ('request_plain','lifted','ordinary_fn'):need(type(c[k]) is bool,'capture bool not actual')
    return b'\1'+string(c['access_kind'],v)+opt(c['access_checked_unit_sha256'],lambda s:string(s,v))+v.vi(c['source_hi'])+v.vi(c['source_lo'])+v.hash_pack(c['source_def_hash'])+bytes([c['request_plain']])+opt(c['request_op'],v.vi)+bytes([c['lifted'],c['ordinary_fn']])+string(c['concrete_gate'],v)+string(c['reason'],v)

def pack_proof(p,specialization,gate):
    v=gate.v;key=gate.key_diag(p['request_key'])
    # Independently deserialize the actual complete TyNode array too.
    types=wire.Wire(v.rawhex(p['request_key']['types_hex']));type_rows=types.types();types.finish()
    need(len(type_rows)==p['request_key']['type_count'],'exact key packed type rows differ')
    cfg=v.digest_bytes(p,'cfg');facts=v.digest_bytes(p,'facts');env=p['env_rows']
    need(all(type(r['index']) is int and r['index']==i for i,r in enumerate(env)),'non-dense retained environment')
    return (v.vi(p['source_hi'])+v.vi(p['source_lo'])+v.hash_pack(p['source_def_hash'])+key+
            opt(specialization,v.hash_pack)+cfg+facts+v.vec(p['slots'],v.vi)+
            v.vec(env,lambda r:gate.subject(r['subject']))+v.vec(env,lambda r:v.hash_pack(r['def_hash']))+
            v.vec(env,lambda r:v.hash_pack(r['sig_hash']))+v.vec(env,lambda r:v.vec(r['edges'],lambda e:opt(e,v.vi))))

def old_r1_suffix(r,gate):
    cap=pack_capture(r['capture_observation'],gate.v)
    plain=opt(r['plain_proof'],lambda p:pack_proof(p,r['specialization'],gate))
    z=cap+plain
    need(len(z)==r['checked_unit_appended_bytes'] and sha(z)==r['checked_unit_appended_sha256'],'actual original R1 suffix reconstructed Pack differs')
    return z

def request_memo_from_nonlifted(p,gate):
    v=gate.v;raw=gate.key_diag(p['request_key'])+b'\0'
    return v.derive('b2.query.instance.v6',raw).hex()

def new_suffix(row,gate):
    # Successful captured special classes expose enough packed fields to
    # reconstruct all six actual appended R3b InstanceBody Option values.
    v=gate.v;s=row['status'];z=None
    if s=='checked_layer_op':
        p=row['layer_proof'];route=v.vi(p['flat_op'])+v.vi(p['source_member'])+v.vi(p['source_body'])+v.hash_pack(p['layer_contract_sig_hash'])+string(p['access_cfg_sha256'],v)
        analysis=pack_proof(p,row['specialization'],gate)
        z=opt('layer_written_op_captured',lambda x:string(x,v))+b'\1'+route+b'\1'+analysis+b'\0'*3
    elif s=='checked_derived_op':
        p=row['derived_proof'];route=b'\0'+v.vi(p['trait_op'])+v.vi(p['dense_op'])+opt(p['written_ops'],lambda x:v.vec(x,v.vi))+v.hash_pack(p['contract_sig_hash'])+string(p['access_cfg_sha256'],v)
        analysis=pack_proof(p['graph'],row['specialization'],gate)
        z=b'\0'*3+opt('special_body_captured',lambda x:string(x,v))+b'\1'+route+b'\1'+route+analysis
    elif s=='checked_lifted':
        p=row['lifted_proof'];route=b'\1'+v.hash_pack(p['parent_unit_id'])+v.hash_pack(p['parent_source_hash'])+v.hash_pack(p['callback_owner_def_hash'])+v.vi(p['parent_closure_ordinal'])+v.hash_pack(row['unit_id'])+string(p['callback_input_cfg_sha256'],v)+v.hash_pack(p['callback_sig_hash'])+string(p['request_parameter_sha256'],v)+v.vi(p['request_parameter_bytes'])
        analysis=pack_proof(p['graph'],row['specialization'],gate)
        z=b'\0'*3+opt('special_body_captured',lambda x:string(x,v))+b'\1'+route+b'\1'+route+analysis
    elif row['layer_reason'] is None and row['special_reason'] is None:
        z=b'\0'*6
    if z is not None:
        need(len(z)==row['r1_checked_unit_appended_bytes'] and sha(z)==row['r1_checked_unit_appended_sha256'],'new special Option suffix reconstructed Pack differs')
    return z
