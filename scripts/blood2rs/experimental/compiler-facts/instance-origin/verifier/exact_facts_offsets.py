#!/usr/bin/env python3
"""Decode pinned compiler Facts Pack from byte zero, not by fragment search.
No semantic lowering, no compiler execution, no inferred ownership parents.
The accepted field schema is restricted to the exact hashed source files below.
"""
from pathlib import Path
import hashlib,json
SOURCE_EVIDENCE={
 'compiler/ir/facts.blood':'3c6fa97ea01313d438167807f5aafc159b1ff3520b5ec9da4f62eba91da5e8c3',
 'compiler/ir/sig.blood':'6f94123f110be2c42a7fe0b7c152c63fc2d9965635a538496e56f0fa2a500657',
 'compiler/ir/cfg_ids.blood':'3683b5ad7127e0eb65296d2a9f2488f72fa18063aed9a47e9ab2b2f12fb31936',
 'compiler/ir/hash.blood':'5ff868d5fc1d05483c26093e538fc67a82ba3cfa58975ca5c78ac027fb79b953',
 'compiler/ir/id.blood':'74ff861216b7b3d8193786890d80c9d083bc90bdd873d510745603c819ec8673',
 'std/bind/scalars.blood':'8ef3055a0c725ab965a400ea6450677348fb68d45bf9202460f2dc5e94a2ffed',
 'std/bind/pack.blood':'c07f5ba989476e735c5c59d2e25c66d3ede8582d6835c39f65b682f0a4fc0cbf',
 'std/bind/pack_derive.blood':'421782147af564262db70a106c94515877a9a90ecf99f33dfe6642e9590f37ab',
}
def need(ok,msg):
    if not ok:raise ValueError(msg)
def sha(raw):return hashlib.sha256(raw).hexdigest()
def canonical(x):return json.dumps(x,sort_keys=True,separators=(',',':'),allow_nan=False).encode()
def source_pin(root):
    root=Path(root);need(root.is_absolute() and root.resolve(strict=True)==root,'noncanonical Facts Pack source root')
    for n,h in SOURCE_EVIDENCE.items():
        p=root/n
        need(p.is_file() and not p.is_symlink() and p.resolve(strict=True)==p and sha(p.read_bytes())==h,'Facts Pack source drift '+n)
    return dict(SOURCE_EVIDENCE)
def wire_u(n):
    out=bytearray()
    while n>=128:out.append((n&127)|128);n>>=7
    out.append(n);return bytes(out)
class Reader:
    def __init__(self,raw):
        need(type(raw) is bytes and bool(raw),'Facts Pack bytes absent');self.raw=raw;self.pos=0;self.spans={}
    def byte(self):
        need(self.pos<len(self.raw),'truncated byte');v=self.raw[self.pos];self.pos+=1;return v
    def uint(self,bits=64):
        start=self.pos;n=0
        for i in range(10):
            a=self.byte();n|=(a&127)<<(7*i)
            if a<128:
                need(n<2**bits and self.raw[start:self.pos]==wire_u(n),'noncanonical or oversized unsigned word');return n
        raise ValueError('unterminated unsigned word')
    def u32(self):return self.uint(32)
    def u16(self):return self.uint(16)
    def bool(self):
        a=self.byte();need(a in (0,1),'invalid packed bool');return bool(a)
    def tag(self,n):
        a=self.uint();need(a<n,'unknown packed enum variant');return a
    def opt(self,fn):
        a=self.byte();need(a in (0,1),'invalid packed optional tag');return fn() if a else None
    def vec(self,fn):
        n=self.uint();need(n<=len(self.raw)-self.pos,'vector length exceeds remaining Pack bytes')
        return [fn() for _ in range(n)]
    def field(self,name,fn):
        need(name not in self.spans,'duplicate decoder field');start=self.pos;v=fn()
        self.spans[name]=[start,self.pos];return v
    def step(self):
        tag=self.tag(5);k=('field','variant_field','element','deref','union_field')[tag]
        variant=self.u32() if tag==1 else None
        index=self.u32() if tag in (0,1,4) else None
        return {'kind':k,'index':index,'variant':variant}
    def steps(self):return self.vec(self.step)
    def param_path(self):return (self.u32(),self.steps())
    def origin_source(self):
        t=self.tag(6)
        if t in (0,1,2,4):return (t,self.u32(),self.steps())
        if t==3:return (t,self.u16())
        return (t,)
    def result_origin(self):return (self.steps(),self.tag(2),self.vec(self.origin_source),self.opt(self.u32))
    def escape_row(self):return (self.u32(),self.steps(),self.tag(2),self.vec(self.origin_source),self.tag(4))
    def sig(self):
        f=self.field;v=self.vec
        return {
         'hash':f('sig.hash',lambda:[self.uint() for _ in range(4)]),
         'reads':f('sig.reads',lambda:v(lambda:v(self.param_path))),
         'changes':f('sig.changes',lambda:v(lambda:v(self.param_path))),
         'origins':f('sig.origins',lambda:v(lambda:v(lambda:v(self.param_path)))),
         'total':f('sig.total',self.bool),
         'deterministic':f('sig.deterministic',self.bool),
         'worker_sync':f('sig.worker_sync',self.bool),
         'transient':f('sig.transient',lambda:v(self.u32)),
         'lent_only':f('sig.lent_only',lambda:v(self.u32)),
         'slot_bounds':f('sig.slot_bounds',lambda:v(lambda:(self.u32(),self.tag(7)))),
         'result_origins':f('sig.result_origins',lambda:v(lambda:v(self.result_origin))),
         'escapes':f('sig.escapes',lambda:v(self.escape_row)),
         'unshared_extern':f('sig.unshared_extern',lambda:self.opt(lambda:(self.uint(),self.uint()))),
         'host_reach':f('sig.host_reach',self.u32),
         'op_host_reach':f('sig.op_host_reach',lambda:v(self.u32)),
         'may_interrupt':f('sig.may_interrupt',self.bool),
         'op_may_interrupt':f('sig.op_may_interrupt',lambda:v(self.bool)),
        }
    def point(self,g):
        k=self.tag(4);i=self.u32();need(i<g['op_count' if k in (1,2) else 'block_count'],'ownership point outside graph')
        return ('entry','before','after','term')[k]+':'+str(i)
    def loan(self,g):
        l={'holder':self.opt(self.u32),'lenders':self.vec(self.u32),'kind':('view','mut')[self.tag(2)],'starts':self.point(g),'ends':self.vec(lambda:self.point(g))}
        return l,self.opt(self.u32)
    def drop(self,g):return {'place':self.u32(),'at':self.point(g)}
    def arg_at(self,g):
        op,arg=self.u32(),self.u32();need(op<g['op_count'],'argument effect op outside graph');return op,arg
    def facts(self,g):
        sig=self.field('sig',self.sig)
        release=self.field('release',lambda:self.vec(lambda:('read','copy','take','drop_after')[self.tag(4)]))
        loans=self.field('loans',lambda:self.vec(lambda:self.loan(g)))
        drops=self.field('drops',lambda:self.vec(lambda:self.drop(g)))
        arg=self.field('arg_changes',lambda:self.vec(lambda:(self.arg_at(g),self.vec(self.steps))))
        transient=self.field('transient_args',lambda:self.vec(lambda:self.arg_at(g)))
        lent=self.field('lent_args',lambda:self.vec(lambda:self.arg_at(g)))
        complete=self.field('complete',self.bool);need(self.pos==len(self.raw),'trailing Facts Pack bytes')
        return sig,release,loans,drops,arg,transient,lent,complete
def verify_facts(g,ownership,raw):
    need(g['facts_complete'] is True,'incomplete graph')
    reader=Reader(raw);sig,release,loans,drops,arg,transient,lent,complete=reader.facts(g)
    need(complete is True,'packed Facts.complete false')
    need(len(release)==g['use_count'] and canonical(release)==canonical([u['release'] for u in g['uses']]),'exact Facts.release projection differs')
    need(canonical([l[0] for l in loans])==canonical(ownership['loans']),'exact Facts.loans projection differs')
    need(canonical(drops)==canonical(ownership['drops']),'exact Facts.drops projection differs')
    for l,parent in loans:
        need((l['holder'] is None or l['holder']<g['place_count']) and all(x<g['place_count'] for x in l['lenders']),'packed loan places out of bounds')
        # The wire serializes Option<u32>; its ownership semantics are not
        # re-inferred by this decoder. Retain the actual parent option.
    need(all(d['place']<g['place_count'] for d in drops),'packed drop place out of bounds')
    start=reader.spans['release'][0];end=reader.spans['drops'][1];blob=raw[start:end]
    hits=[];at=raw.find(blob)
    while at>=0:
        hits.append(at);at=raw.find(blob,at+1)
    return {'exact_pack_schema':'Blood-0.0.28-Facts','facts_sha256':sha(raw),'facts_bytes':len(raw),'field_spans':reader.spans,
            'ownership_span':[start,end],'ownership_bytes_hex':blob.hex(),'equal_fragment_offsets_observed':hits,
            'release_count':len(release),'loan_count':len(loans),'drop_count':len(drops),
            'loan_raw_parent_options':[parent for _,parent in loans],
            'arg_change_count':len(arg),'transient_arg_count':len(transient),'lent_arg_count':len(lent),
            'complete_actual':True,'parent_semantics_inferred':False,'consumer_eligibility_claimed':False}
