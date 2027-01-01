"""R4b static LinkInputs/DevRow/InstRequest exact Pack transport decoder.

Uses the source-reviewed varint, hash and CFG-independent primitives in the
existing R3b wire module.  This never executes or interprets a body. Callback
request environment bytes are digest-bound and intentionally not promoted
to a decoded semantic proof, just as in the R3b lifted-proof gate.
"""
from __future__ import annotations
import struct,hashlib
from r3b_wire import Wire,need,sha
from exact_facts_offsets import wire_u as vi

def hwords(h):
    need(type(h)is str and len(h)==64 and all(c in '0123456789abcdef' for c in h),'bad exact hash words')
    return struct.unpack('<4Q',bytes.fromhex(h))
def hp(h):return b''.join(vi(x)for x in hwords(h))
def op(x,pack):return b'\0' if x is None else b'\1'+pack(x)
def vec(xs,pack):return vi(len(xs))+b''.join(pack(x)for x in xs)
def ident_pack(x):
    return vi(x[0])+vi(x[1])
def key_pack(x):return ident_pack(x[:2])+op(x[2],hp)
def product_pack(x):
    subject,phase,spec=x
    k,id=subject
    return vi(k)+(ident_pack(id)if k==0 else hp(id))+vi(phase)+op(spec,hp)
def input_key_pack(x):
    k,id,kind,spec=x
    return vi(k)+(ident_pack(id)if k==0 else hp(id))+vi(kind)+op(spec,hp)
def call_pack(row):
    return hp(row['unit_id'])+key_pack((row['id_hi'],row['id_lo'],row['specialization']))+bytes([row['target_mask']])
def calls_raw(rows):return vec(rows,call_pack)
def key_order(k):
    return (k[0],k[1],(0,()) if k[2]is None else (1,hwords(k[2])))

class FocusWire(Wire):
    def subject(self):
        t=self.tag(5)
        return (t,self.ident() if t==0 else self.hash())
    def def_subject(self):
        t=self.tag(3)
        return (t,self.ident()) if t==0 else (t,self.hash(),self.u32()) if t==1 else (t,self.hash())
    def dev_key(self):return (*self.ident(),self.opt(self.hash))
    def unit_id(self):return ('symbol' if self.tag(2)==0 else 'content',self.hash())
    def dev_row(self):
        at=self.pos
        link_id=self.unit_id();key=self.dev_key();name=(self.string(),self.string(),self.string());owner=self.string()
        memo=self.hash();stamp=self.hash();sig=self.hash();process=self.bool();counted=self.bool();step_impure=self.bool()
        raw=self.raw[at:self.pos]
        return {'key':key,'link_id':link_id,'name':name,'owner':owner,'memo':memo,'stamp':stamp,'signature':sig,'process':process,'counted':counted,'step_impure':step_impure,'packed_span':(at,self.pos),'packed_sha256':sha(raw)}
    def product(self):
        return (self.subject(),self.tag(14),self.opt(self.hash))
    def capture(self):return self.dev_key(),self.hash()
    def unit_call(self):
        i=self.hash();hi,lo,sp=self.dev_key();mask=self.byte()
        return {'unit_id':i,'id_hi':hi,'id_lo':lo,'specialization':sp,'target_mask':mask}
    def skipvec(self,fn):
        n=self.uint();need(n<=len(self.raw)-self.pos,'bad bounded Pack vector length')
        for _ in range(n):fn()
        return n
    def bir_param(self):return (self.u32(),self.tag(3))
    def bir_ty(self):
        t=self.tag(16)
        if t==2:return t,self.tag(11) # actual BirScalar
        if t in (3,4,7,9,13,14):return t,self.u32()
        if t==5:return t,self.vec(self.u32)
        if t==6:return t,self.u32(),self.u32()
        if t in (10,11):
            p=self.vec(self.bir_param);ret=self.u32();return (t,p,ret,self.bool())if t==11 else (t,p,ret)
        if t==12:return t,self.tag(11),self.u32()
        if t==15:return t,self.tag(4),self.u32()
        return (t,)
    def bir_fork_role(self):
        t=self.tag(7)
        return (t,self.u32())if t in (2,3,5)else (t,self.tag(4))if t==6 else (t,)
    def abi(self):
        at=self.pos
        unit=self.unit_id();params=self.skipvec(self.bir_param);ret=self.u32();self.bool();self.bir_fork_role()
        types=self.skipvec(self.bir_ty);defs=self.skipvec(self.hash)
        self.bool();self.bool();self.tag(4);self.bool()
        return {'id':unit,'params':params,'ret':ret,'types':types,'defs':defs,'sha256':sha(self.raw[at:self.pos])}
    def failure(self):
        at=self.pos
        self.hash();self.u32();errors=self.skipvec(self.u32);self.skipvec(self.hash);self.skipvec(self.bir_ty);self.skipvec(self.hash);self.opt(self.hash)
        return {'errors':errors,'sha256':sha(self.raw[at:self.pos])}
    def callee_edge(self):
        t=self.tag(3)
        if t==0:return t,self.ident()
        if t==1:
            memo=self.hash();template=self.ident();op=self.opt(self.u32);args=self.blob()
            return t,memo,template,op,sha(args),len(args)
        return t,self.u16()
    def summary(self):
        unit=self.unit_id();bucket=self.byte();digest=self.hash();abi=self.opt(self.abi);fail=self.opt(self.failure)
        flags=self.byte();callees=self.skipvec(self.callee_edge);consts=self.skipvec(self.ident);layouts=self.skipvec(self.ident)
        return {'id':unit,'bucket':bucket,'digest':digest,'has_abi':abi is not None,'has_failure':fail is not None,
                'flags':flags,'callees':callees,'consts':consts,'layouts':layouts}
    def closed_node(self):
        t=self.tag(2);key=(t,self.ident() if t==0 else self.hash())
        return key,self.summary()
    def test_cone(self):
        self.ident();self.tag(2);self.hash();self.tag(5);self.hash();self.hash()
    def test_case(self):
        self.ident()
        if self.tag(2)==1:self.uint();self.skipvec(self.uint)
        for _ in range(4):self.bool()
    def runtime_root(self):self.string();self.ident()
    def link_inputs(self):
        # Main-entry static export only, not cohort, library exports, hot image.
        need(self.tag(2)==0,'focused LinkInputs is not original Main entry')
        entry=self.ident();target=self.string();exports=self.vec(self.ident);state=self.opt(self.ident)
        need(not exports and state is None,'library/state-root LinkInputs outside current proof')
        units=self.vec(self.dev_row)
        n=self.uint();need(n<=len(self.raw)-self.pos,'bad closed graph count')
        graph={};callees=0;abi=0;fail=0
        for _ in range(n):
            k,s=self.closed_node();need(k not in graph,'duplicate actual CloseNodeEntry')
            graph[k]=s['id'];callees+=s['callees'];abi+=s['has_abi'];fail+=s['has_failure']
        cones=self.skipvec(self.test_cone);cases=self.skipvec(self.test_case)
        runtime=self.vec(self.unit_id);native_roots=self.vec(self.unit_id);native_units=self.vec(self.unit_id)
        prop_runtime=self.skipvec(self.runtime_root);prop_runtime_units=self.vec(self.unit_id);self.finish()
        need(cones==cases==0 and prop_runtime==0 and not prop_runtime_units,'Main entry contains unexpected test scope')
        need((0,entry)in graph,'actual closed root absent from graph')
        by_key={r['key']:r for r in units};need(len(by_key)==len(units) and units,'duplicate/empty actual DevKey')
        nmatch=0
        for r in units:
            hi,lo,sp=r['key'];k=(0,(hi,lo))if sp is None else (1,sp)
            if k in graph:need(graph[k]==r['link_id'],'actual CloseNode summary linked identity mismatch');nmatch+=1
        return {'entry':entry,'target':target,'units':units,'closed_graph_rows':n,'closed_graph_link_identity_matches':nmatch,
                'summary_callees_count':callees,'summary_abi_count':abi,'summary_failure_count':fail,
                'runtime_unit_ids':runtime,'native_root_ids':native_roots,'native_unit_ids':native_units,
                'complete_pack_consumed':True}
    def canon_inst(self,v):
        at=self.pos
        owner=self.def_subject();op0=self.opt(self.u32);types=self.types();defs=self.vec(self.def_subject)
        before=self.pos;sigs=self.vec(self.hash);after=self.pos
        args=self.vec(self.u32);impls=self.vec(lambda:(self.u32(),self.vec(self.u32),self.vec(self.u32)));bounds=self.vec(lambda:self.vec(self.u32))
        need(len(defs)==len(sigs),'CanonInstKey sub-def signature count mismatch')
        need(all(x<len(types)for x in args),'CanonInstKey argument outside actual type arena')
        need(all(d<len(defs) and all(x<len(types)for x in a) and all(i<len(impls)for i in inner)for d,a,inner in impls)
            and all(i<len(impls)for row in bounds for i in row),'CanonInstKey bound/impl outside arena')
        canonical=self.raw[at:before]+self.raw[after:self.pos]
        plain=op0 is None and not(types or defs or args or impls or bounds)
        if owner[0]==0:subject_id=v.derive('b2.subject.v1',b'\0'+ident_pack(owner[1])).hex()
        elif owner[0]==1:
            purpose=b'literal-callback';subject_id=v.derive('blood.derived.v1',bytes.fromhex(owner[1])+struct.pack('<Q',len(purpose))+purpose+struct.pack('<I',owner[2])).hex()
        else:subject_id=owner[1]
        unit=subject_id if plain else v.derive('b2.inst.lineage.v1',canonical).hex()
        return {'owner':owner,'op':op0,'plain':plain,'canonical_id':unit,'subject_id':subject_id,'packed_sha256':sha(self.raw[at:self.pos]),'canonical_key_sha256':sha(canonical),'type_count':len(types),'defs':len(defs),'args':len(args),'packed_span':(at,self.pos)}
    def inst_request(self,v,parent,child):
        k=self.canon_inst(v);sp=child['key'][2]
        need(sp is not None and k['canonical_id']==child['memo'],'child request canonical UnitId differs')
        need(v.derive('b2.query.instance.v6',self.raw).hex()==sp,'actual request memo digest differs')
        t=self.byte();need(t in (0,1),'invalid request lifted Option')
        owner=k['owner']
        if owner[0]==0:
            need(t==0 and owner[1]==child['key'][:2],'actual nonlifted request owner differs');self.finish()
            return {'kind':'definition','canonical_key':k,'raw_request_complete_decoded':True,'raw_request_bytes':len(self.raw),'request_sha256':sha(self.raw)}
        need(owner[0]==1 and t==1,'external/synthetic request subject outside admitted owner class')
        owner_def=self.hash();parent_id=self.hash();parent_source=self.hash();ordinal=self.u32();target=self.hash()
        need(child['key'][:2]==parent['key'][:2] and owner[1]==parent['memo']==parent_id and owner[2]==ordinal and target==child['memo']==k['subject_id'],'actual lifted callback request parent/ordinal/target differs')
        # Full payload remains SHA/BLAKE3-bound. Its Sig/CFG and environment
        # need the independent retained lifted semantic gate when selected.
        tail=self.raw[self.pos:];need(len(tail)>0,'truncated lifted request')
        return {'kind':'lifted','canonical_key':k,'raw_request_bytes':len(self.raw),'request_sha256':sha(self.raw),
                'owner_def':owner_def,'parent_id':parent_id,'parent_source':parent_source,'ordinal':ordinal,'target':target,
                'raw_request_complete_decoded':False,'actual_callback_header_decoded_bytes':self.pos,
                'opaque_callback_payload_bytes':len(tail),'opaque_callback_payload_sha256':sha(tail)}

def one(raw,method):
    r=FocusWire(raw);x=getattr(r,method)();r.finish();return x
def parse_calls(raw):
    r=FocusWire(raw);x=r.vec(r.unit_call);r.finish();need(calls_raw(x)==raw,'UnitCall Pack not canonical');return x
def parse_products(raw):
    r=FocusWire(raw);x=r.vec(r.product);r.finish();need(vec(x,product_pack)==raw,'Product vector Pack differs');return x
def parse_captures(raw):
    r=FocusWire(raw);x=r.vec(r.capture);r.finish();need(vec(x,lambda z:key_pack(z[0])+hp(z[1]))==raw,'capture vector Pack differs')
    need([a for a,_ in x]==sorted((a for a,_ in x),key=key_order) and len({a for a,_ in x})==len(x),'actual capture key ordering/uniqueness differs');return x

def expected_parent_key(child):
    hi,lo,sp=child['key'];need(sp is not None,'plain key has no InstRequest parameter')
    return (0,(hi,lo),7,sp)
def request_for_child(parent,child,calls,entries,v):
    edges=[r for r in calls if (r['id_hi'],r['id_lo'],r['specialization'])==child['key']]
    need(len(edges)==1 and edges[0]['unit_id']==child['memo'],'specialized child not unique actual parent Calls')
    key=expected_parent_key(child);raw=entries.get(key);need(raw is not None,'actual parent Parameters missing exact child key')
    return key,FocusWire(raw).inst_request(v,parent,child)
