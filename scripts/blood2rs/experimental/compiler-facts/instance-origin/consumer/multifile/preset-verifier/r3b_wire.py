"""Independent source-pinned Blood Pack decoders for special proof coordinates.
No authored/body execution. Unknown fields/variants are refused.
"""
from __future__ import annotations
import struct
from exact_facts_offsets import Reader,need,sha

class Wire(Reader):
    def bytes_n(self,n):
        need(type(n) is int and 0<=n<=len(self.raw)-self.pos,'truncated packed byte vector')
        at=self.pos;self.pos+=n;return self.raw[at:self.pos]
    def blob(self):return self.bytes_n(self.uint())
    def string(self):return self.blob().decode('utf8')
    def hash(self):return b''.join(self.uint().to_bytes(8,'little') for _ in range(4)).hex()
    def ident(self):return (self.uint(),self.uint())
    def finish(self):need(self.pos==len(self.raw),'trailing packed record bytes')
    def slot_path(self):return {'slots':self.vec(self.u16),'forwarded':self.bool()}
    def binder(self):return ('view','mut','move')[self.tag(3)]
    def param(self):return {'binder':self.binder(),'ty':self.u32()}
    def type_node(self):
        t=self.tag(19);kind=('unit','never','bool','int','float','str','named','param','slice','array','tuple','simd','buf','fn','closure','view','mut','variant','infer')[t]
        x={'kind':kind}
        if t==3:x.update(signed=self.bool(),bits=self.byte())
        elif t==4:x['bits']=self.byte()
        elif t==6:x.update(slot=self.slot_path(),args=self.vec(self.u32))
        elif t==7:x['index']=self.u32()
        elif t in (8,12,15,16):x['elem']=self.u32()
        elif t==9:x.update(length=self.u32(),elem=self.u32())
        elif t==10:x['items']=self.vec(self.u32)
        elif t==11:x.update(lane=self.u32(),width=self.u32())
        elif t in (13,14):
            x.update(params=self.vec(self.param),ret=self.u32())
            if t==14:x['forwards_fails']=self.bool()
        elif t==17:x.update(slot=self.slot_path(),variant=self.u32())
        elif t==18:raise ValueError('unsealed type infer node in checked Pack')
        return x
    def types(self):return self.vec(self.type_node)
    def from_step(self,depth=0):
        need(depth<32,'from repeat depth')
        t=self.tag(5);kind=('field','position','element','rest','repeat')[t]
        return (kind,self.string()) if t==0 else (kind,self.u32()) if t==1 else (kind,self.vec(lambda:self.from_step(depth+1))) if t==4 else (kind,)
    def from_row(self):
        root=self.tag(3);index=self.u32() if root else None
        return (root,index,self.vec(lambda:(self.tag(3),self.u32(),self.vec(self.from_step))))
    def budget(self):return {'copies':self.opt(self.uint),'allocs':self.opt(self.uint),'steps':self.opt(self.uint),'runtime':self.bool()}
    def fork_role(self):
        t=self.tag(6)
        return (t,self.u32()) if t in (1,2,4) else (t,self.tag(4)) if t==5 else (t,)
    def header(self):
        return {'hash':self.hash(),'ret':self.u32(),'param_count':self.u32(),'overflow':self.tag(3),
                'always_inline':self.bool(),'inline_hint':self.bool(),'cold':self.bool(),'inline_never':self.bool(),
                'needs':self.vec(self.slot_path),'fails':self.vec(self.slot_path),'budget':self.opt(self.budget),'holes':self.u32(),
                'group':self.opt(lambda:(self.hash(),self.u32(),self.u32())),'export_name':self.opt(self.string),'target_mask':self.byte(),
                'signal_safe':self.bool(),'target_features':self.u16(),'linear_params':self.vec(self.u32),'from':self.vec(self.from_row),
                'self_formals':self.opt(lambda:self.vec(self.u32)),'adapter':self.tag(5),'publish_local':self.opt(self.u32),'lifted':self.bool(),'fork_role':self.fork_role()}
    def local(self):
        ty=self.u32();binder=self.binder();role=self.tag(3);ex=('whole','apart')[self.tag(2)] if role==2 else None
        return {'type_id':ty,'mode':binder,'role':('user','loop_source','pattern_root')[role],'pattern_exit':ex,'pres_local':self.opt(self.u32)}
    def evidence(self):
        t=self.tag(2)
        return (t,self.u32(),self.u32()) if t==0 else (t,self.slot_path(),self.vec(self.u32),self.vec(self.u32))
    def root(self):return {'root_kind':('local','temp','arena')[self.tag(3)],'root_id':self.u32()}
    def cfg_step(self,erased):
        tag=self.tag(5);variant=self.u32() if tag==1 else None
        index=self.u32() if tag in (0,1,4) else None
        temp=self.u32() if tag==2 and not erased else None
        return {'kind':('field','variant_field','element','deref','union_field')[tag],'index':index,'variant':variant,'index_temp':temp}
    def place(self):return self.root()|{'steps':self.vec(lambda:self.cfg_step(False)),'type_id':self.u32(),'path_id':self.u32(),'up':self.opt(self.u32)}
    def path(self):return self.root()|{'steps':self.vec(lambda:self.cfg_step(True)),'up':self.opt(self.u32)}
    def use(self):return {'place':self.u32(),'how':('view','mut','move','value','copy')[self.tag(5)],'acquire_op':self.u32()}
    def callee(self):
        tag=self.tag(5);r={'callee_kind':('slot','self','member','member_of_slot','local')[tag],'callee_slot':None,'callee_member':None,'callee_local':None}
        if tag in (0,3):r['callee_slot']=self.u16()
        if tag in (2,3):r['callee_member']=self.u32()
        if tag==4:r['callee_local']=self.u32()
        return r
    def arg(self):
        t=self.tag(2);i=self.u32();return {'use_id':i,'temp':None} if t==0 else {'use_id':None,'temp':i}
    def scalar(self):
        t=self.tag(6);kind=('quote_def','lit','text','const','unary','binary')[t];r={'kind':kind}
        if t==0:r['slot']=self.u16()
        elif t==1:r['bits']=self.uint()
        elif t==2:r['text']=self.string()
        elif t==3:r['target']=self.callee()
        elif t==4:r['op']=self.tag(3)
        else:r['op']=self.tag(18)
        return r
    def op(self):
        t=self.tag(13);kind=('read','fill','bind','make','call','intrinsic','pure','closure','assert','enter','leave','scope_end','splice_mut')[t];r={'kind':kind}
        if t==0:r.update(dst=self.u32(),site=self.u32())
        elif t==1:r.update(dst=self.u32(),src=self.u32())
        elif t==2:r.update(local=self.u32(),site=self.u32())
        elif t==3:
            dst=self.u32();s=self.tag(5);r.update(dst=dst,shape=s,variant=self.u32() if s==1 else None,parts=self.vec(self.u32))
        elif t==4:r.update(dst=self.u32(),callee=self.callee(),args=self.vec(self.arg),type_args=self.vec(self.u32),evidence=self.vec(self.u32),conventions=self.vec(self.binder))
        elif t==5:r.update(dst=self.u32(),intrinsic=self.u32(),args=self.vec(self.arg),type_args=self.vec(self.u32),closure=self.opt(self.u32))
        elif t==6:r.update(dst=self.u32(),scalar=self.scalar(),args=self.vec(self.arg),traps=self.bool())
        elif t==7:r.update(dst=self.u32(),closure=self.u32(),captures=self.vec(self.u32))
        elif t==8:r['cond']=self.u32()
        elif t in (9,10):r['arena']=self.u32()
        elif t==11:r['locals']=self.vec(self.u32)
        elif t==12:r['site']=self.u32()
        return r
    def catch(self):return (self.u32(),self.slot_path(),self.u32(),self.u32())
    def term(self):
        t=self.tag(11);kind=('goto','branch','switch','fallible','return','raise','unreachable','trap','open','nonlocal','interrupt')[t];r={'kind':kind}
        if t==0:r['to']=self.u32()
        elif t==1:r.update(cond=self.u32(),yes=self.u32(),no=self.u32())
        elif t==2:r.update(on=self.u32(),arms=self.vec(lambda:(self.uint(),self.u32())),default=self.opt(self.u32))
        elif t==3:r.update(ok=self.u32(),failures=self.vec(self.catch),interrupt=self.opt(self.u32))
        elif t==4:r['value']=self.u32()
        elif t==5:r.update(row=self.u32(),value=self.u32(),trace=self.tag(2))
        elif t==7:r['trap']=self.tag(15)
        elif t==9:r.update(nonlocal_kind=self.tag(5),value=self.opt(self.u32))
        elif t==8:raise ValueError('unsealed Cfg Term.Open')
        return r
    def block(self):return {'ops':self.vec(self.u32),'term':self.term(),'loop_head':self.opt(self.u32),'term_span':self.opt(self.u32),'params':self.vec(self.u32),'edge_args':self.vec(lambda:(self.u32(),self.vec(self.u32)))}
    def inline_meta(self):return self.vec(lambda:(self.tag(5),self.u32(),self.opt(self.u32),self.opt(self.slot_path)))
    def closure(self,depth):
        r={'params':self.vec(self.u32),'captures':self.vec(self.u32),'capture_modes':self.vec(self.binder),'ret':self.u32()}
        start=self.pos;body=self.cfg(depth+1);r['body_span']=[start,self.pos];r['body_sha256']=sha(self.raw[start:self.pos]);r['body']=body
        r['inline']=self.opt(self.inline_meta);r['adapter']=self.tag(5);return r
    def block_call(self):
        return (self.u32(),self.opt(lambda:(self.u32(),self.u32())),self.opt(lambda:(self.opt(self.u32),self.opt(self.u32))),self.opt(lambda:(self.u32(),self.u32())))
    def spliced_call(self):
        return (self.opt(self.u32),self.opt(self.u32),self.callee(),self.vec(lambda:(self.binder(),self.opt(self.u32),self.opt(self.u32))),self.vec(lambda:(self.u32(),self.u32(),self.u32())),self.u32(),self.vec(self.u32))
    def source_value(self):return (self.u32(),self.u32(),self.u32(),self.opt(self.u32),self.opt(self.u32))
    def condition(self):return (self.u32(),self.u32(),self.tag(4),self.bool(),self.bool(),self.opt(self.u32),self.opt(self.u32),self.opt(self.u32),self.opt(self.u32))
    def cfg(self,depth=0):
        need(depth<=64,'unbounded nested packed Cfg depth')
        at=self.pos
        r={'exporter_source_values':self.vec(self.source_value),'exporter_conditions':self.vec(self.condition),
           'header':self.header(),'types':self.types(),'locals':self.vec(self.local),'evidence':self.vec(self.evidence),
           'closures':self.vec(lambda:self.closure(depth)),'entry':self.u32(),'blocks':self.vec(self.block),
           'ops':self.vec(self.op),'spans':self.vec(lambda:self.opt(self.u32)),'temps':self.vec(self.u32),
           'places':self.vec(self.place),'paths':self.vec(self.path),'uses':self.vec(self.use),
           'block_calls':self.vec(self.block_call),'spliced_calls':self.vec(self.spliced_call),
           'capture_facts':self.vec(lambda:self.closure(depth)),'suppressed_calls':self.vec(self.u32)}
        r['packed_span']=[at,self.pos];r['packed_sha256']=sha(self.raw[at:self.pos]);return r
    def impl_access(self):
        # AccessUnit bool, then BodyMemberSealed. ImplOps stores actual
        # length-delimited packed Cfg vectors, not inline Cfg structures.
        need(self.bool() is False,'actual Access variant is not Solved')
        need(self.byte()==0,'unexpected nonempty ImplOps Access.analysis')
        lin=self.ident();definition=self.hash();need(self.tag(6)==2,'actual solved Access kind is not ImplOps')
        at=self.pos;n=self.uint();need(n<=len(self.raw)-self.pos,'invalid dense Access op count');ops=[]
        for _ in range(n):
            start=self.pos;raw=self.blob();need(raw,'empty actual dense Access op bytes');ops.append({'length_delimited_span':[start,self.pos],'payload_bytes':len(raw),'sha256':sha(raw),'raw':raw})
        slots=self.vec(lambda:self.opt(self.ident));written=self.opt(lambda:self.vec(self.u32));spliced=self.vec(lambda:self.vec(self.ident))
        summary=self.opt(self.sig);is_deferred=self.bool();deferred_for_caller=self.bool();handoff=self.opt(self.ident);all_spliced=self.vec(self.ident)
        self.finish();need(len(ops)==len(spliced) and (written is None or (len(written)==len(ops) and len(set(written))==len(written))),'dense Access route table shape differs')
        return {'lineage':lin,'def_hash':definition,'ops':ops,'slot_lineages':slots,'written_ops':written,'op_spliced':spliced,
                'facts_sig':summary,'is_deferred':is_deferred,'deferred_for_caller':deferred_for_caller,'handoff_target':handoff,'spliced':all_spliced,'ops_count_offset':at}
    def input_key(self):
        t=self.tag(5);subject=self.ident() if t==0 else self.hash()
        return (t,subject,self.tag(8),self.opt(self.hash))
    def parameters(self):
        n=self.uint();need(n<=len(self.raw)-self.pos,'parent Parameters length invalid');out={};rows=[]
        for i in range(n):
            at=self.pos;k=self.input_key();value=self.blob()
            need(k not in out,'duplicate actual parent Parameters key')
            out[k]=value;rows.append({'index':i,'key':k,'packed_span':[at,self.pos],'value_bytes':len(value),'value_sha256':sha(value)})
        self.finish();return out,rows
    def generic(self):return {'bounds':self.vec(lambda:(self.slot_path(),self.vec(self.u32))),'linear':self.bool(),'default':self.opt(self.u32)}
    def fn_sig(self):
        at=self.pos;h=self.hash();gen=self.vec(self.generic);types=self.types();need(self.tag(11)==0,'callback signature not Fn')
        node={'params':self.vec(self.param),'ret':self.u32(),'needs':self.vec(self.slot_path),'fails':self.vec(self.slot_path),
              'has_requires':self.bool(),'intrinsic':self.opt(self.string),'inline':self.bool(),'budget':self.opt(self.budget),
              'from':self.vec(self.from_row),'export_name':self.opt(self.string),'inline_uses':self.vec(lambda:self.tag(3)),
              'forwards_fails':self.bool(),'defaults':self.vec(lambda:self.opt(self.u32))}
        need(self.uint()==0,'callback signature has nonempty unprojected SigValue table')
        return {'hash':h,'generics':gen,'types':types,'node':node,'packed_span':[at,self.pos]}
    def lifted_request_prefix(self,key_bytes):
        need(self.bytes_n(len(key_bytes))==key_bytes,'actual callback request canonical key bytes differ')
        need(self.byte()==1,'callback request has no actual lifted tuple')
        owner=self.hash();parent=self.hash();parent_source=self.hash();ordinal=self.u32();target=self.hash()
        signature=self.fn_sig();cfg=self.cfg()
        # Environment signatures may include arbitrary SigNode and default-value
        # graphs; preserve the exact opaque tail, not a guessed decoded payload.
        tail=self.raw[self.pos:];need(bool(tail),'truncated callback request environment and test tier')
        return {'owner_def':owner,'parent_id':parent,'parent_source':parent_source,'ordinal':ordinal,'target':target,
                'signature':signature,'cfg':cfg,'decoded_prefix_bytes':self.pos,'opaque_request_tail_bytes':len(tail),'opaque_request_tail_sha256':sha(tail)}
    def form_content(self):return {'form':self.blob(),'slots':self.vec(self.ident)}
    def slot_use(self):return (self.bool(),self.bool(),self.bool())
    def open_row(self):
        t=self.tag(12);e=self.u32()
        if t in (2,8):return (t,e,self.string())
        if t==9:return (t,e,self.vec(self.u32),self.bool())
        if t==10:return (t,e,self.u32())
        return (t,e)
    def dot_owner(self):
        t=self.tag(2)
        if t==0:return ('nominal',self.u16())
        h=self.tag(7)
        if h in (4,5):
            scalar=self.tag(12);return ('builtin',h,scalar,self.u32()) if h==5 else ('builtin',h,scalar)
        return ('builtin',h)
    def slot_form(self):
        need(self.bytes_n(5)==b'SLF3\x05','unknown SlotForm magic/version')
        stem=self.hash();iface=self.hash();canon=self.blob();uses=self.vec(lambda:(self.u32(),self.u16()));slots=self.vec(self.slot_use)
        init=self.vec(lambda:(self.uint(),self.vec(self.uint)));open_rows=self.vec(self.open_row);dots=self.vec(lambda:(self.string(),self.dot_owner(),self.u16()))
        self.finish();need(bool(canon) and all(slot<len(slots) for at,slot in uses),'stored use outside exact SlotForm slot count')
        need(all(t<len(slots) and (o[0]!='nominal' or o[1]<len(slots)) for _,o,t in dots),'stored dot target outside exact SlotForm slot count')
        tag=canon[41] if canon[0]==254 and len(canon)>=42 else canon[0]
        need(tag<11,'invalid canonical DefTag')
        return {'stem':stem,'iface_stem':iface,'canon':canon,'uses':uses,'slot_uses':slots,'init_orders':init,'open_rows':open_rows,'dots':dots,'def_tag':tag}
    def sidecar(self):
        need(self.byte()==5,'unknown FormSidecar version')
        owner=self.tag(3);owner_digest=self.hash() if owner==2 else None
        kinds=self.vec(lambda:(lambda t:(t,None if t==0 else self.hash()))(self.tag(2)))
        docs=self.string();member_docs=self.vec(lambda:(self.string(),self.string()))
        need(all(member_docs[i-1][0]<member_docs[i][0] for i in range(1,len(member_docs))),'unsorted/duplicate FormSidecar member_docs')
        params=self.vec(lambda:self.vec(self.string));locals=self.vec(self.string);types=self.vec(self.string);self.finish()
        return {'owner':owner,'owner_digest':owner_digest,'kinds':kinds,'docs':docs,'member_docs':member_docs,'op_params':params,'locals':locals,'type_params':types}

def cfg_decode(raw):
    r=Wire(raw);data=r.cfg();r.finish();return data

def form_envelope(content):
    raw=content['form'];need(len(raw)>=10 and raw[-4:]==b'BUK1','actual Form bucket suffix missing')
    size=int.from_bytes(raw[-8:-4],'little');need(size+8<=len(raw),'actual Form bucket suffix length invalid')
    end=len(raw)-8-size;rr=Wire(raw[end:-8]);buckets=rr.vec(rr.hash);rr.finish()
    sort_key=lambda s:struct.unpack('<4Q',bytes.fromhex(s))
    need(all(sort_key(buckets[i-1])<sort_key(buckets[i]) for i in range(1,len(buckets))),'actual Form bucket digests unordered')
    need(end>=10,'actual Form sidecar trailer absent');side_size=int.from_bytes(raw[end-4:end],'little');need(side_size<=end-10,'actual Form sidecar length invalid')
    side_end=end-4;cut=side_end-side_size;flags=raw[0];need((flags&63)<3,'unknown Form trust tag')
    sf=Wire(raw[1:cut]).slot_form();side=Wire(raw[cut:side_end]).sidecar()
    need(len(side['kinds'])==len(sf['slot_uses']),'actual SlotForm/sidecar slot counts differ')
    follow=iter(content['slots']);targets=[]
    for kind,digest in side['kinds']:
        try:targets.append(('follow',next(follow)) if kind==0 else ('pinned',digest))
        except StopIteration:raise ValueError('actual Form follow target missing')
    need(next(follow,None) is None,'extra actual Form follow target')
    return {'flags':flags,'buckets':buckets,'slot_form':sf,'sidecar':side,'targets':targets,'sidecar_span':[cut,side_end],'slot_form_span':[1,cut]}

def decode_content(raw):r=Wire(raw);c=r.form_content();r.finish();return c

def generated_primary(raw):
    c=decode_content(raw);form=c['form']
    if len(form)>=8 and form[-4:]==b'GBT1':
        n=int.from_bytes(form[-8:-4],'little');need(n+8==len(form),'invalid actual GeneratedBatch length')
        r=Wire(form[:n]);primary=r.opt(r.form_content);entries=r.vec(lambda:(r.uint(),r.form_content()));r.finish()
        need(primary is not None and len({i for i,_ in entries})==len(entries),'actual Generated primary absent or duplicate companion')
        slots=[];seen=set()
        for part in [primary]+[e for _,e in entries]:
            for x in part['slots']:
                if x not in seen:seen.add(x);slots.append(x)
        need(slots==c['slots'],'actual GeneratedBatch outer slot union differs')
        return form_envelope(primary),{'batch':True,'companion_indices':[i for i,_ in entries]}
    return form_envelope(c),{'batch':False,'companion_indices':[]}
