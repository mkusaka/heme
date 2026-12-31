"""How each Blood std function and method is spelled in Rust."""
import os

R=P=None
# Blood computes these itself (std/math); IEEE 754 does not fix their last digit
MATH={'exp','exp2','expm1','tanh','sinh','cosh','ln','log1p','log2','log10','pow','cbrt','sin','cos','tan','atan','asin','acos','hypot','atan2','erf','erfc'}
def bind_env(g): globals().update({k:g[k] for k in('R','P','N','INTS','WID','BOOL','U64','U8','STR','UNIT','BYTES','NEVER','re','rn','PRIM','sliced','mkun')});init();more()
STDCONST={};STDFN={};METHOD={};STDNAME={'std.sys.close_quiet':'rt::sys::close_quiet'}
def init():
    u64l=lambda r: R(r.c+'u64',U64) if r.lit and r.c.isdigit() else r
    I=lambda n:P(n)
    STDCONST.update({
     'std.os.ENOTSUP':('libc::ENOTSUP',P('i32')),'std.os.EBUSY':('libc::EBUSY',P('i32')),
     'std.os.ENOSYS':('libc::ENOSYS',P('i32')),'std.os.EINTR':('libc::EINTR',P('i32')),'std.os.ENOSPC':('libc::ENOSPC',P('i32')),
     'std.f64.PI':('std::f64::consts::PI',P('f64')),
     'std.f64.INFINITY':('f64::INFINITY',P('f64')),
    })
    def m0(tn,n):
        def d(f): METHOD[(tn,n)]=f;return f
        return d
    def a(s,e,i,t=None): q=e.args[i].e;return q if isinstance(q,R) else s.ex(q,t)
    def simple(name,ts,ret,k='val',fal=None):
        def f(s,e,x):
            cs=[]
            for q,t in zip(e.args,ts):
                m,t=t if isinstance(t,tuple) and t[0] in('mut','move') else ('',t)
                cs.append(s.coerce_arg(s.ex(q.e,t),q.mode or m,t))
            return R(f'{name}({", ".join(cs)})',ret,k,fal=fal)
        return f
    BS=('slice',U8)
    for w in('u16','u32','u64'):
        for en in('be','le'):
            STDFN[f'std.bytes.load_{w}_{en}']=simple(f'load_{w}_{en}',[BS,U64],P(w))
            STDFN[f'std.bytes.store_{w}_{en}_slice']=simple(f'store_{w}_{en}',[('mut',BS),U64,P(w)],UNIT)
            STDFN[f'std.bytes.store_{w}_{en}']=simple(f'store_{w}_{en}',[('mut',BS),U64,P(w)],UNIT)
    def minmax(nm):
        def f(s,e,x):
            r=s.ex(e.args[0].e,x);q=s.ex(e.args[1].e,r.t if r.t and r.t[0]!='int' else x)
            if r.t and r.t[0]=='int' and q.t and q.t[0]!='int': r=s.ex(e.args[0].e,q.t)
            r,q=s.rv(r),s.rv(q);t=r.t if r.t and r.t[0]!='int' else q.t
            if r.lit: r,q=q,r
            if r.lit: return R(f'{r.c}{(t or U64)[1] if t and t[0]=="path" else "u64"}.{nm}({q.c})',t or U64)
            if t in(P('f64'),P('f32')): return R(f'rt::float_{nm}({r.c}, {q.c})',t)
            us=f'({r.us}).{nm}({q.us})' if r.us and q.us else None
            return R(f'{s.par(r,95)}.{nm}({q.c})',t,us=us)
        return f
    STDFN['std.num.min']=minmax('min');STDFN['std.num.max']=minmax('max')
    def memrep(s,e,x):
        r=s.ex(e.args[0].e);s.mark(r);q=s.ex(e.args[1].e,r.t)
        c=r.c if r.k=='mref' else '&mut '+r.c
        return R(f'std::mem::replace({c}, {s.own(q,r.t)})',r.t)
    STDFN['std.mem.replace']=memrep
    # A slice of the arena of a `provide { std.mem.Arena }`. It lives as long as the block, as the vector does.
    STDFN['std.slice.new']=lambda s,e,x:R(f'&mut rt::filled::<{s.ty(s.w.norm(e.targs[0]))}>({s.rv(s.ex(e.args[1].e,s.w.norm(e.targs[0]))).c}, {s.rv(s.ex(e.args[0].e,U64)).c})[..]',P('slice',s.w.norm(e.targs[0])),'mref')
    def wipe(s,e,x):
        b=s.ex(e.args[0].e);t=b.t[1] if b.t and b.t[0]=='view' else b.t
        if t==P('SipKey'):
            s.mark(b);s.w.used.add('std.crypto.sipkey_volatile_zero');return R(f'rt::crypto::sipkey_volatile_zero(&mut {b.c})',UNIT)
        if not(t==P('Vec',U8) or t==BYTES): s.warn(f'wipe of {t}',e.line);return R('todo_wipe!()',UNIT)
        s.mark(b);return R(f'rt::crypto_volatile_zero_vec_u8(&mut {b.c})',UNIT)
    STDFN['Wipe.wipe_in_place']=STDFN['std.crypto.Wipe.wipe_in_place']=wipe
    # `@intrinsic("atomic_addr")` of a key, and the barrier behind which its zeros stay.
    STDFN['std.crypto.sipkey_addr']=STDFN['sipkey_addr']=lambda s,e,x:R(f'std::ptr::from_ref(&*{s.ex(e.args[0].e).c}).addr() as u64',U64)
    def task(nm):
        def go(s,r):
            r=s.rv(r);t=r.t[2] if r.t and len(r.t[2])==2 else [None,None]
            if nm=='cancel': return R(f'{r.c}.cancel()',UNIT)
            if nm=='join_ok': return R(f'rt::sure({r.c}.join())',t[0])
            return R(f'{r.c}.join()',P('Result',*t))
        STDFN['std.tasks.Task.'+nm]=lambda s,e,x: go(s,s.ex(e.args[0].e,P('Task',*map(s.w.norm,e.targs)) if len(e.targs or [])==2 else None))
        METHOD[('Task',nm)]=lambda s,r,e,x: go(s,r)
    for q in('join','join_ok','cancel'): task(q)
    def memtake(s,e,x):
        r=s.ex(e.args[0].e);s.mark(r);c=r.c if r.k=='mref' else '&mut '+r.c
        return R(f'std::mem::take({c})',r.t)
    STDFN['std.mem.take']=memtake
    # `Hash.hash(x)`, called by its trait
    def memswap(s,e,x):
        r=s.ex(e.args[0].e);q=s.ex(e.args[1].e);s.mark(r);s.mark(q)
        return R(f'std::mem::swap({r.c if r.k=="mref" else "&mut "+r.c}, {q.c if q.k=="mref" else "&mut "+q.c})',UNIT)
    STDFN['std.mem.swap']=memswap
    def sizeof(s,e,x): return R(f'std::mem::size_of::<{s.ty(e.targs[0])}>() as u64',U64,'val',80)
    STDFN['std.mem.size_of']=sizeof
    STDFN['std.mem.align_of']=lambda s,e,x:R(f'std::mem::align_of::<{s.ty(e.targs[0])}>() as u64',U64,'val',80)
    FD=P('Fd');IOE=P('IoError');ST=P('Stat')
    STDFN['std.os.target']=lambda s,e,x:R('target_os()',P('Os'))
    STDFN['std.os.target_os']=lambda s,e,x:R('target_os() as u8',U8,'val',80)
    STDFN['std.slice.len']=lambda s,e,x:(lambda r:s.method(r,'len',N('call',f=N('dot',e=e.args[0].e,name='len',line=e.line),targs=[],args=[],line=e.line),x))(s.ex(e.args[0].e,None))
    STDFN['std.slice.to_vec']=lambda s,e,x:(lambda r:R(s.par(r,95)+'.as_bytes().to_vec()',P('Vec',U8)) if (r.t[1] if r.t and r.t[0]=='view' else r.t)==STR else R(s.par(r,95)+'.to_vec()',P('Vec',s.elem(r.t))))(s.ex(e.args[0].e,None))
    STDFN['std.perf.now_ns']=lambda s,e,x:R('now_ns()',U64)
    STDFN['std.sys.write_at_non_append_fd']=simple('fs::write_at',[FD,U64,BS],U64,fal=IOE)
    STDFN['std.sys.mmap_shm_rw_fd']=simple('SharedReadWriteMap::map',[FD],P('SharedReadWriteMap'),fal=IOE)
    STDFN['std.bytes.to_str']=simple('bytes_to_str',[BS],STR,fal=P('Malformed'))
    STDFN['std.text.from_utf8_slice']=simple('bytes_to_str',[BS],STR,fal=P('Malformed'))
    def bytes_eq(s,e,x):
        q=[s.borrow(a(s,e,i,BS),BS) for i in(0,1)]
        if all(c.startswith('b"') for c in q): q=[c+'[..]' for c in q]  # two literals of different lengths have different types
        # a `Vec` that was just made does not compare with a `&Vec`
        return R(' == '.join(f'({c})[..]' if c.startswith('match ') else f'*{c}' if c.startswith('&') and q[1-i].startswith('match ') else c for i,c in enumerate(q)),BOOL,'val',40)
    asfn=simple('rt::bytes::eq',[BS,BS],BOOL)
    def bytes_eq_fn(s,e,x):
        if s.tests: return bytes_eq(s,e,x)
        s.w.used.add('std.bytes.eq');return asfn(s,e,x)
    STDFN['std.bytes.eq']=bytes_eq_fn
    STDFN['std.slice.eq']=bytes_eq
    STDFN['std.text.eq_ignore_ascii_case']=lambda s,e,x:R(f'{s.par(a(s,e,0,STR),95)}.eq_ignore_ascii_case({s.borrow(a(s,e,1,STR),STR)})',BOOL)
    STDFN['std.text.ascii_lower']=lambda s,e,x:R(f'{s.par(s.rv(a(s,e,0,U8)),95)}.to_ascii_lowercase()',U8)
    STDFN['std.text.ascii_upper']=lambda s,e,x:R(f'{s.par(s.rv(a(s,e,0,U8)),95)}.to_ascii_uppercase()',U8)
    STDFN['std.slice.copy_bytes']=simple('copy_into',[('mut',BS),BS],U64)
    STDFN['std.arena.narrow_u32']=lambda s,e,x:s.cast(a(s,e,0,U64),'u32')

    STDFN['std.r#test.TempDir.with_prefix']=None
    STDNAME['std.test.TempDir.close_quiet']='rt::TempDir::close_quiet'
    STDNAME['std.test.TempDir.path']='rt::TempDir::path'
    dropc=lambda s,e,x:R(f'drop({s.ex(e.args[0].e).c})',UNIT)
    STDFN['std.SharedRwPin.release']=dropc
    STDFN['std.SharedReadWriteMap.close']=lambda s,e,x:R(f'close_map({s.ex(e.args[0].e).c})',UNIT,fal=IOE)
    STDFN['std.SharedReadMap.close']=STDFN['std.SharedReadWriteMap.close']
    STDFN['std.SharedReadWriteMap.empty']=lambda s,e,x:R('SharedReadWriteMap::empty()',P('SharedReadWriteMap'))
    f64=P('f64');MF=P('Malformed')
    def meth(nm,mut=False):
        def f(s,e,x):
            b=s.ex(e.args[0].e)
            if mut: s.mark(b)
            return s.method(b,nm,N('call',f=N('dot',e=e.args[0].e,name=nm,line=e.line),targs=[],args=e.args[1:],line=e.line),x)
        return f
    STDFN['std.text.push']=meth('push',True)
    METHOD[('any','show')]=lambda s,b,e,x:(lambda o:(s.mark(o),R(f'rt::Piece::put({b.c if b.k in("ref","mref") else "&"+b.c}, {o.c if o.k=="mref" else "&mut "+o.c})',UNIT))[1])(s.ex(e.args[0].e,STR))
    METHOD[('Bytes','push_str_range')]=lambda s,b,e,x:(s.mark(b),R(f'rt::bytes::push_str_range({b.c if b.k=="mref" else "&mut "+b.c}, {s.ex(e.args[0].e,STR).c}, {s.rv(s.ex(e.args[1].e,U64)).c}, {s.rv(s.ex(e.args[2].e,U64)).c})',UNIT))[1]
    STDFN['std.bytes.Bytes.push_str_range']=simple('rt::bytes::push_str_range',[('mut',P('Bytes')),STR,U64,U64],UNIT)
    METHOD[('any','eq')]=lambda s,b,e,x:(lambda q:R(f'{s.rv(b).c if b.k!="mref" else "*"+b.c} == {s.rv(q).c if q.k!="mref" else "*"+q.c}',BOOL,'val',40))(s.ex(e.args[0].e,b.t))
    for w in PRIM: STDFN[f'std.{w}.black_box']=lambda s,e,x,w=w:R(f'std::hint::black_box::<{w}>({s.rv(s.ex(e.args[0].e,P(w))).c})',P(w))
    # `T.check(v)` of the type of std that is a `char`: its rule is the one of Rust
    STDFN['std.text.Char.check']=lambda s,e,x:R(f'char::from_u32({s.rv(s.ex(e.args[0].e,P("u32"))).c}).map(u32::from)',P('Option',P('u32')))
    METHOD[('any','index')]=lambda s,b,e,x:R(s.par(b,95)+'.index()',P('u64'))
    STDFN['std.arena.check_ordinal_bound']=lambda s,e,x:R(f'assert!({s.rv(s.ex(e.args[0].e,U64)).c} < {s.rv(s.ex(e.args[1].e,U64)).c})',UNIT)
    METHOD[('Ordering','then')]=lambda s,b,e,x:R(f'{s.par(b,95)}.then({s.ex(e.args[0].e,P("Ordering")).c})',P('Ordering'))
    METHOD[('Fd','mmap_ro_fd')]=lambda s,b,e,x:s.pathcall(['std','os','mmap_ro_fd'],N('call',f=N('dot',e=N('dot',e=N('name',v='std',line=e.line),name='os',line=e.line),name='mmap_ro_fd',line=e.line),targs=[],args=[N('arg',mode='',name=None,e=N('done',r=b,line=e.line))]+list(e.args),line=e.line),x)
    METHOD[('Proof','assert_ok')]=lambda s,b,e,x:R(f'let () = {b.c}',UNIT,'stmt',10)
    # intrinsics of std, in heme-rt/src/intrinsics.rs
    STDFN['std.raw_str_view']=lambda s,e,x:R(f'rt::raw_str_view({s.borrow(a(s,e,0,BS),BS)})',STR,'ref')
    def _g(s,e,x):
        b=a(s,e,0,BYTES);s.mark(b);return R(f'rt::grow_u8({b.c if b.k=="mref" else "&mut "+b.c}, {s.rv(a(s,e,1,U64)).c}, {s.rv(a(s,e,2,U64)).c})',UNIT)
    STDFN['std.grow_u8']=_g;STDFN['std.bigint.big_grow_u8']=_g
    STDFN['std.text.concat']=lambda s,e,x:R(f'rt::str_concat({s.borrow(a(s,e,0,STR),STR)}, {s.borrow(a(s,e,1,STR),STR)})',STR)
    for n in('std.bigint.big_raw_str','std.enc_raw_str','std.json_raw_str'): STDFN[n]=lambda s,e,x:R(f'Str::from(rt::raw_str_view({s.borrow(a(s,e,0,BS),BS)}))',STR)
    for n,q in(('store_u64_le',U64),('store_u32_le',P('u32'))): STDFN['std.'+n]=simple(n,[('mut',BS),U64,q],UNIT)
    for n in('std.bigint.big_into_str','std.enc_into_str','std.json_into_str'): STDFN[n]=lambda s,e,x:R(f'Str::from(rt::text_into_str({s.own(a(s,e,0,BYTES),BYTES)}, {s.rv(a(s,e,1,U64)).c}))',STR)
    STDFN['Vec.with_capacity_u8']=STDFN['std.Vec.with_capacity_u8']=lambda s,e,x:R(f'Vec::<u8>::with_capacity({s.asus(s.ex(e.args[0].e,U64))})',P('Vec',U8))
    def _show(s,e,x):
        b,o=s.ex(e.args[0].e),s.ex(e.args[1].e);s.mark(o)
        return R(f'Piece::put({b.c if b.k in("ref","mref") else "&"+b.c}, {o.c if o.k=="mref" else "&mut "+o.c})',UNIT)
    STDFN['std.Show.show']=_show
    STDFN['std.u64.carrying_add']=lambda s,e,x:R(f'rt::carrying_add({s.rv(a(s,e,0,U64)).c}, {s.rv(a(s,e,1,U64)).c}, {s.rv(a(s,e,2,BOOL)).c})',('tup',[U64,BOOL]))
    STDFN['std.u64.borrowing_sub']=lambda s,e,x:R(f'rt::borrowing_sub({s.rv(a(s,e,0,U64)).c}, {s.rv(a(s,e,1,U64)).c}, {s.rv(a(s,e,2,BOOL)).c})',('tup',[U64,BOOL]))
    def _mutslice(f,*more,ret=UNIT):
        def g(s,e,x):
            b=s.ex(e.args[0].e);s.mark(b);m=b.c if b.k=='mref' else '&mut '+(b.c[1:] if b.c.startswith('&') and b.c.endswith(']') else b.c)
            return R(f'{f}({", ".join([m]+[s.borrow(a(s,e,i+1,t),t) for i,t in enumerate(more)])})',ret)
        return g
    for ty in('BigInt',):
        METHOD[(ty,'hash')]=lambda s,b,e,x:R(f'Hash::hash({b.c if b.k in("ref","mref") else "&"+b.c})',U64)
    STDFN['std.Ordering.reverse']=lambda s,e,x:R(f'{s.par(s.rv(s.ex(e.args[0].e,P("Ordering"))),95)}.reverse()',P('Ordering'))
    METHOD[('Ordering','reverse')]=lambda s,b,e,x:R(f'{s.par(s.rv(b),95)}.reverse()',P('Ordering'))
    STDFN['std.Default.default']=lambda s,e,x:R('Default::default()',x)
    STDFN['std.mem.volatile_zero']=_mutslice('rt::volatile_zero');STDFN['std.mem.volatile_zero_slice']=_mutslice('rt::volatile_zero')
    STDFN['std.crypto.sha256_blocks_raw']=_mutslice('rt::sha256::blocks',BS)
    STDFN['std.crypto.sha1_blocks_hw_raw']=_mutslice('rt::sha1::blocks',BS,ret=BOOL)
    STDFN['std.Eq.eq']=lambda s,e,x:s.compare('==',a(s,e,0,None),a(s,e,1,None),e)
    def _ord(s,e,x):
        p=a(s,e,0,None);q=a(s,e,1,p.t);ref=lambda r:r.c if r.k in('ref','mref') else '&'+s.par(r,90)
        return R(f'{s.par(p,95)}.cmp({ref(q)})' if p.t and p.t[0]!='int' else f'Ord::cmp({ref(p)}, {ref(q)})',P('Ordering'))
    STDFN['std.Ord.cmp']=STDFN['Ord.cmp']=_ord
    for w in('f32','f64'): STDFN[f'std.{w}.fma']=lambda s,e,x,w=w:R(f'{s.par(s.rv(a(s,e,0,P(w))),95)}.mul_add({s.rv(a(s,e,1,P(w))).c}, {s.rv(a(s,e,2,P(w))).c})',P(w))
    def _hash(s,e,x):
        p=a(s,e,0,None);return R(f'rt::Hash::hash({p.c if p.k in("ref","mref") or p.t and p.t[0]=="view" else "&"+s.par(p,90)})',U64)
    STDFN['std.Hash.hash']=STDFN['Hash.hash']=_hash
    METHOD[('Vec','drain_with')]=lambda s,b,e,x:R(f'{s.par(b,95)}.into_iter().for_each({s.closure(e.args[0].e,("fn",[("move",b.t[2][0] if b.t and b.t[2] else None)],UNIT,None))})',UNIT)
    STDFN['std.text.with_capacity']=lambda s,e,x:R(f'Str::with_capacity({s.asus(s.ex(e.args[0].e,U64))})',STR)
    def trimmed(s,r):  # a view of a value that nobody holds would outlive it
        c=s.par(r,95)+'.trim_ascii()';return R(f'Str::from({c})',STR) if r.k=='val' and not r.lit and r.t==STR and r.c.endswith(')') else R(c,STR,'ref')
    STDFN['std.text.trim']=lambda s,e,x:trimmed(s,s.ex(e.args[0].e,STR))
    STDFN['std.text.is_ascii_digit']=lambda s,e,x:R(f'{s.par(s.rv(s.ex(e.args[0].e,U8)),95)}.is_ascii_digit()',BOOL)
    STDFN['std.text.is_ascii_alpha']=lambda s,e,x:R(f'{s.par(s.rv(s.ex(e.args[0].e,U8)),95)}.is_ascii_alphabetic()',BOOL)
    STDFN['std.bytes.of_str']=lambda s,e,x:R(f'{s.par(s.ex(e.args[0].e,STR),95)}.as_bytes().to_vec()',P('Vec',U8))
    STDFN['std.bytes.starts_with']=lambda s,e,x:R(f'{s.par(s.ex(e.args[0].e,BS),95)}.starts_with({s.borrow(s.ex(e.args[1].e,BS),BS)})',BOOL)
    pass
    def _unordered(s,e,x):
        # A float NaN has no order, and neither has what holds one. A type of its own says so in its `impl Ord`.
        r=a(s,e,0,None);t=r.t[1] if r.t and r.t[0]=='view' else r.t
        def may(t):  # True: a float, False: never, None: not known here
            if t is None: return None
            if t in(P('f64'),P('f32')): return True
            if t[0]=='tup': q=[may(z) for z in t[1]]
            elif t[0] in('arr','slice'): q=[may(t[1])]
            elif t[0]=='path' and t[1] in('Vec','Option','Result','Box'): q=[may(z) for z in t[2]]
            elif t==STR or t[0]=='path' and t[1] in PRIM: return False
            elif t[0]=='path':
                im=[i for i in s.w.impls.get(t[1].split('.')[-1],[]) if s.w.norm(i.tr)[1].split('.')[-1]=='Ord']
                if not im: return None
                d=next((f for i in im for f in i.fns if f.name=='unordered'),None)
                if d is None: return False  # what the trait says
                b=d.body.stmts if d.body else [];return False if len(b)==1 and getattr(b[0],'e',None) is not None and b[0].e.k=='bool' and b[0].e.v=='false' else None
            else: return None
            return None if any(z is not False for z in q) else False
        m=may(t)
        if m is True: return R(f'{s.par(s.rv(r),95)}.is_nan()',BOOL)
        if m is False: return R(f'{{ let _ = {s.borrow(r,r.t)}; false }}',BOOL,'val',0)
        if t and (t[0] in('arr','slice') and may(t[1]) or t[0]=='path' and t[1]=='Vec' and may(t[2][0])): return R(f'{s.par(r,95)}.iter().any(|v| v.is_nan())',BOOL)
        s.warn(f'unordered of {t}',e.line);return R('todo_unordered!()',BOOL)
    STDFN['std.Ord.unordered']=STDFN['Ord.unordered']=_unordered
    STDFN['std.num.clamp']=lambda s,e,x:R(f'rt::clamp({s.rv(s.ex(e.args[0].e,x)).c}, {s.rv(s.ex(e.args[1].e,x)).c}, {s.rv(s.ex(e.args[2].e,x)).c})',x or(e.targs and s.w.norm(e.targs[0]) or s.ex(e.args[0].e,x).t))
    STDFN['std.clamp_bounds_ok']=lambda s,e,x:R(f'rt::clamp_bounds_ok({s.rv(s.ex(e.args[0].e,e.targs and s.w.norm(e.targs[0]) or None)).c}, {s.rv(s.ex(e.args[1].e,e.targs and s.w.norm(e.targs[0]) or None)).c})',BOOL)
    STDFN['std.rt.str_clear']=lambda s,e,x:R(f'{s.par(s.ex(e.args[0].e,STR),95)}.clear()',UNIT)
    STDFN['std.rt.str_reserve']=lambda s,e,x:R(f'{s.par(s.ex(e.args[0].e,STR),95)}.reserve({s.asus(s.ex(e.args[1].e,U64))})',UNIT)
    STDCONST['std.f64.SIGN']=('(1u64 << 63)',U64)
    def sipused(s,n): s.w.used.add('std.crypto.SipKey.'+n);return 'SipKey'
    METHOD[('SipKey','hash13')]=lambda s,b,e,x:sipused(s,'hash13') and R(f'{s.par(s.rv(b),95)}.hash13({s.borrow(s.ex(e.args[0].e,BS),BS)})',U64)
    METHOD[('SipKey','hash13_le')]=lambda s,b,e,x:sipused(s,'hash13_le') and R(f'{s.par(s.rv(b),95)}.hash13_le({s.rv(s.ex(e.args[0].e,U64)).c}, {s.rv(s.ex(e.args[1].e,U64)).c})',U64)
    STDFN['std.time.Month']=lambda s,e,x:s.ex(e.args[0].e,U8)
    STDFN['std.time.Day']=lambda s,e,x:s.ex(e.args[0].e,U8)
    STDCONST_T=0
    STDFN['std.os.linux']=lambda s,e,x:R('cfg!(target_os = "linux")',BOOL)
    STDFN['std.os.macos']=lambda s,e,x:R('cfg!(target_os = "macos")',BOOL)
    METHOD[('SharedReadMap','is_live')]=lambda s,b,e,x:R('true',BOOL)
    for ty in('str',):
        for n in('display_safe','to_str_lossy'): METHOD[(ty,n)]=lambda s,b,e,x:b
    # Rust's generic Pattern argument does not coerce &Str to &str, e.g.
    # when binding a tuple field by reference. Normalize without cloning.
    def pattern(s,r):
        c=s.borrow(r,STR)
        if r.lit or os.environ.get('B2R_STRICT_SOURCE')!='1': return c
        return f'::core::convert::AsRef::<str>::as_ref({c})'
    STDFN['std.text.ends_with']=lambda s,e,x:R(f'{s.par(a(s,e,0,STR),95)}.ends_with({pattern(s,a(s,e,1,STR))})',BOOL)
    STDFN['std.text.show']=lambda s,e,x:(lambda q:R(f'rt::shown_text({q.c if q.k in("ref","mref") or q.t and q.t[0]=="view" else "&"+s.par(q,90)})',STR))(s.ex(e.args[0].e))
    STDFN['std.tape.fresh_biased']=simple('Tape::fresh_biased',[U64],P('Tape'))
    STDFN['std.tape.fresh']=simple('Tape::fresh',[U64],P('Tape'))
    STDFN['std.perf.heap_allocs']=lambda s,e,x:R('heap_allocs()',U64)
    STDFN['std.SharedReadMap.from_bytes']=simple('SharedReadMap::from_bytes',[BS],P('SharedReadMap'));STDFN['std.SharedReadMap.from_vec']=STDFN['std.SharedReadMap.from_bytes']


    STDFN['-']=simple('set_file_mode',[FD,P('u32')],UNIT,fal=IOE);

    STDCONST['std.time.CIVIL_MIN_DAY']=('-784_353_015_833i64',P('i64'));STDCONST['std.time.CIVIL_MAX_DAY']=('784_351_576_776i64',P('i64'))
    STDFN['std.perf.steps']=lambda s,e,x:R('rt::perf::steps()',U64)
    STDNAME['std.SharedRwPin.release']='drop'
    for n in('with','without','union','intersection','contains','contains_all','intersects','is_empty','bits','toggled'):
        def _flags(s,b,e,x,n=n): return R(f'{s.par(b,95)}.{n}({", ".join(s.rv(s.ex(q.e,b.t if n in("union","intersection","contains_all","intersects") else b.t[2][0])).c for q in e.args)})',BOOL if n in('contains','contains_all','intersects','is_empty') else P('u8') if n=='bits' else b.t)
        METHOD[('Flags8',n)]=_flags
    STDFN['std.Flags8.empty']=lambda s,e,x:R('rt::Flags8::empty()',x or P('Flags8',s.w.norm(e.targs[0])))
    STDFN['std.Flags8.of']=lambda s,e,x:R(f'rt::Flags8::of({s.rv(s.ex(e.args[0].e,s.w.norm(e.targs[0]) if e.targs else x[2][0] if x else None)).c})',x or P('Flags8',s.w.norm(e.targs[0])))
    STDFN['std.test.assert_eq_str']=lambda s,e,x:R(f'rt::assert_text(&{s.par(s.ex(e.args[0].e,STR),90)}, &{s.par(s.ex(e.args[1].e,STR),90)}, &{s.par(s.ex(e.args[2].e,STR),90)})',UNIT)
    STDFN['std.test.assert_eq']=lambda s,e,x:(lambda a,b:R(f'assert!({s.compare("==",a,b,e).c}, "{{}}", {s.ex(e.args[0].e,STR).c})',UNIT))(s.ex(e.args[1].e),s.ex(e.args[2].e))
    STDFN['std.arena.Ordinal.index']=lambda s,e,x:R(f'{s.par(s.ex(e.args[0].e),95)}.index()',U64)




    TP=P('Tape');SF=P('SimFs');FF=P('SimFsFaults');mTP=('mut',TP);mSF=('mut',SF)
    STDFN['std.Tape.replaying']=simple('Tape::replaying',[('slice',U64)],TP);STDFN['std.Tape.replaying_strict']=simple('Tape::replaying_strict',[('slice',U64)],TP)
    def drawn(s,b,n,cs,rt):  # a draw that says how the next one is made comes first
        c=f'{b}.{n}({", ".join(cs)})'
        if not any(re.search(r'(?<![\w.])'+re.escape(b)+r'\.',q) for q in cs): return R(c,rt)
        return R('{ '+' '.join(f'let draw_{i}__ = {q};' for i,q in enumerate(cs))+f' {b}.{n}({", ".join(f"draw_{i}__" for i in range(len(cs)))}) }}',rt,'val',90)
    for n,ts,rt in[('pick',[U64],U64),('uint_span',[U64,U64],U64),('int_span',[P('i64'),P('i64')],P('i64')),('bool',[],BOOL)]:
        METHOD[('Tape',n)]=(lambda n,ts,rt:lambda s,b,e,x:(s.mark(b),drawn(s,s.par(b,95),n,[s.rv(s.ex(q.e,t)).c for q,t in zip(e.args,ts)],rt))[1])(n,ts,rt)
    METHOD[('Tape','draw')]=lambda s,b,e,x:(s.mark(b),R(f'{s.par(b,95)}.pick_any()',U64))[1]
    def tshow(s,b,e,x): s.mark(b);r=s.ex(e.args[1].e);return R(f'{s.par(b,95)}.show({s.ex(e.args[0].e,STR).c}, {r.c if s.cp(r.t) or r.k in("ref","mref") else "&"+r.c})',UNIT)
    METHOD[('Tape','show')]=tshow
    STDNAME['std.sync.Shared.release_mutex']='drop'
    def nmx(s,e,x):
        t=s.w.norm(e.targs[0]) if e.targs else (x[2][0][2][0] if x and x[0]=='path' and x[1]=='Shared' and x[2] and x[2][0][1]=='Mutex' else None)
        r=s.ex(e.args[0].e,t);t=t or r.t;return R(f'std::sync::Arc::new(rt::sync::Mutex::new({s.own(r,t)}))',P('Shared',P('Mutex',t)))
    STDFN['std.sync.Shared.new_mutex']=nmx
    STDFN['std.sync.Shared.new_atomic']=lambda s,e,x:R(f'std::sync::Arc::new({"std::sync::atomic::AtomicU64" if __import__("b2r").CONF.std else "rt::Atomic"}::new({s.rv(s.ex(e.args[0].e,U64)).c}))',P('Shared',P('Atomic',U64)))
    STDNAME['std.sync.Shared.release_atomic']='drop'
    def wmx(s,b,cl,x):
        t=b.t[2][0][2][0] if b.t and b.t[1]=='Shared' and b.t[2] and b.t[2][0][1]=='Mutex' else None
        n=cl.params[0][1];cl.params=[('mut',n,t)];c=s.closure(cl,None);rt=s.last_ret
        c=re.sub(r'^\|[^|]*\|',lambda m:f'|{rn(n)}: &mut {s.ty(t)}|'+(f' -> {s.ty(rt)} ' if c[m.end():].lstrip().startswith('{') and rt and rt[0]!='never' and rt[0]!='int' else ''),c,count=1)
        return R(f'({c})(&mut *{s.par(b,95)}.lock())',rt)
    METHOD[('Shared','share')]=lambda s,b,e,x:R(f'std::sync::Arc::clone({b.c if b.k in("ref","mref") else "&"+s.par(b,90)})',b.t[1] if b.t and b.t[0]=='view' else b.t)
    def twx(s,b,e,x):
        """`Mutex.try_with`: `None` when another thread holds the lock"""
        t=b.t[2][0] if b.t and b.t[2] else None;cl=e.args[0].e;n=cl.params[0][1];cl.params=[('mut',n,t)];c=s.closure(cl,None);rt=s.last_ret
        if s.last_fal not in(None,P("Infallible")): s.warn('try_with whose action fails',e.line)
        return R(f'{s.par(b,95)}.try_with({c})',P('Option',rt or UNIT))
    METHOD[('Mutex','try_with')]=twx
    METHOD[('Shared','with_mutex')]=lambda s,b,e,x:wmx(s,b,e.args[0].e,x)
    def wat(s,b,e,x):
        c=s.closure(e.args[0].e,('fn',[('',b.t[2][0])],x,None));return R(f'rt::sync::with(&{s.par(b,90)}, {c})',s.last_ret or x)
    METHOD[('Shared','with')]=wat
    def wst(s,e,x):
        cl=e.args[1].e
        if len(e.targs)>1 and not cl.ret: cl.ret=e.targs[1]
        return wmx(s,s.ex(e.args[0].e),cl,x)
    STDFN['std.sync.Shared.with_mutex']=wst


    METHOD[('Fd','borrow')]=lambda s,b,e,x:b
    METHOD[('Fd','raw_fd')]=lambda s,b,e,x:R(s.par(b,95)+'.raw',P('i32'))
    METHOD[('SharedRwHandle','is_open')]=lambda s,b,e,x:R(s.par(b,95)+'.is_open()',BOOL)
    METHOD[('SipKey','hash24')]=lambda s,b,e,x:sipused(s,'hash24') and R(f'{s.par(s.rv(b),95)}.hash24({s.borrow(s.ex(e.args[0].e,BS),BS)})',U64)
    STDFN['std.time.millis']=lambda s,e,x:(s.w.used.add('type Duration'),R(f'rt::Duration {{ ns: {s.par(s.rv(s.ex(e.args[0].e,P("i64"))),75)} * 1_000_000 }}',P('Duration')))[1]
    STDFN['std.test.fail_msg']=lambda s,e,x:R(f'assert!(false, "{{}}", {s.ex(e.args[0].e,STR).c})',UNIT,'val',5)  # what follows it in Blood still has to be there
    STDFN['std.test.assert_msg']=lambda s,e,x:R(f'assert!({s.ex(e.args[0].e,BOOL).c}, "{{}}", {s.ex(e.args[1].e,STR).c})',UNIT)


    CMD=P('Command')

    @m0('Bytes','write_spare')
    def _(s,b,e,x): return R(f'write_spare({s.coerce_arg(b,"mut",BYTES)}, {s.rv(s.ex(e.args[0].e,U64)).c}, {s.closure(e.args[1].e,("fn",[("mut",P("SpareWriter"))],UNIT,None))})',U64)
    @m0('SpareWriter','push')
    def _(s,b,e,x): return R(f'{b.c}.push({s.rv(s.ex(e.args[0].e,U8)).c})',UNIT)
    @m0('SpareWriter','fill')
    def _(s,b,e,x): return R(f'{b.c}.fill({s.rv(s.ex(e.args[0].e,U8)).c}, {s.rv(s.ex(e.args[1].e,U64)).c})',UNIT)
    @m0('Bytes','into_str')
    def _(s,b,e,x): return R(f'rt::bytes_into_str({s.own(b,BYTES)})',STR,fal=P('Malformed'))
    @m0('Box','view')
    def _(s,b,e,x): return R(s.par(b,95)+'.as_ref()' if False else ('&**' if b.k in('ref','mref') else '&*')+s.par(b,90),b.t[2][0],'ref',90)
    @m0('Box','get')
    def _(s,b,e,x): return s.rv(R(('&**' if b.k in('ref','mref') else '&*')+s.par(b,90),b.t[2][0],'ref',90))
    @m0('Box','take')
    def _(s,b,e,x): return R('*'+s.par(b,90),b.t[2][0],'val',90)
    # ---- Vec / Bytes / slices
    def m(tn,*ns):
        def d(f):
            for n in ns:
                for t in (tn if isinstance(tn,tuple) else (tn,)): METHOD[(t,n)]=f
            return f
        return d
    VB=('Vec','Bytes');ALL=('Vec','Bytes','slice')
    def el(s,b): return s.elem(b.t)
    @m(ALL+('str','view'),'len','len_linear')
    def _(s,b,e,x): return s.lenof(b)
    @m(ALL+('str',),'is_empty','is_empty_linear')
    def _(s,b,e,x): return R(s.par(b,95)+'.is_empty()',BOOL)
    def mutb(s,b): s.mark(b);return b.c if b.k=='mref' else '&mut '+s.par(b,90)
    @m('Vec','try_push')
    def _(s,b,e,x): return R(f'rt::try_push({mutb(s,b)}, {s.own(s.ex(e.args[0].e,el(s,b)),el(s,b))})',P('Result',UNIT,el(s,b)))
    @m('Vec','push','push_linear')
    def _(s,b,e,x):
        q=s.ex(e.args[0].e,el(s,b));how='push_grown' if s.w.grown and el(s,b) not in(None,U8) else 'push'
        return R(f'{s.par(b,95)}.{how}({s.own(q,el(s,b)) if el(s,b) else q.c})',UNIT)
    @m('Bytes','push_byte')
    def _(s,b,e,x): return R(f'rt::push_byte({mutb(s,b)}, {s.rv(s.ex(e.args[0].e,U8)).c})',UNIT)
    @m('Bytes','push_bytes')
    def _(s,b,e,x): return R(f'rt::push_bytes({mutb(s,b)}, {s.bytesof(e.args[0].e)})',UNIT)
    @m('Vec','push_bytes')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.extend_from_slice({s.borrow(s.ex(e.args[0].e,("slice",U8)),("slice",U8))})',UNIT)
    @m(VB,'append_copy')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.extend_from_slice({s.borrow(s.ex(e.args[0].e,b.t),("slice",el(s,b)))})',UNIT)
    @m('Vec','append_move')
    def _(s,b,e,x): q=s.ex(e.args[0].e,b.t);return R(f'rt::append_move({mutb(s,b)}, {s.own(s.taken(q),b.t)})',UNIT)
    @m('Bytes','push_str')
    def _(s,b,e,x): return R(f'rt::push_bytes({mutb(s,b)}, {s.bytesof(e.args[0].e,STR)})',UNIT)
    @m(ALL+('str',),'view_of','view_linear')
    def _(s,b,e,x):
        t=('slice',U8) if b.t in(BYTES,STR,('view',STR)) else ('slice',el(s,b))
        r=R(s.borrow(b,t),t,'val',90 if s.borrow(b,t).startswith('&') else 95);r.reb=b.k=='mref' and r.c==b.c and b.t[0]!='slice';r.root=b.root or b.name;return r
    @m(ALL,'view_of_mut')
    def _(s,b,e,x): return R(('&mut *'+b.c if re.match(r'^\w+$',b.c) else b.c) if b.k=='mref' else '&mut '+s.par(b,90),('slice',el(s,b)),'mref',90)
    def rng(s,e,i,j):
        p,q=s.asus(s.ex(e.args[i].e,U64)),s.asus(s.ex(e.args[j].e,U64));return ('' if p=='0' else p),q
    @m('Bytes','view_range')
    def _(s,b,e,x):
        p,q=rng(s,e,0,1)
        if q==s.par(b,95)+'.len()': q=''
        return R(sliced(s.par(b,95),p,q),('slice',U8),'val',90)
    @m(ALL,'slice_u8')
    def _(s,b,e,x):
        p,q=rng(s,e,0,1);return R(sliced(s.par(b,95),p,q),('slice',el(s,b)),'val',90)
    # A `buf` is written up to its room and gets longer. `Vec` and `Bytes` stop at their length.
    isbuf=lambda b:type(b.t).__name__=='BufT' or bool(b.t) and b.t[0]=='view' and type(b.t[1]).__name__=='BufT'
    def bufcopy(s,b,args,t=None):
        q=[s.ex(z.e,y) for z,y in zip(args,[U64,t,U64,U64])]
        if q[1].t is None: s.warn('copy_from_slice: source type',args[1].e.line if hasattr(args[1].e,'line') else 0);return R('todo_copy!()',UNIT)
        return R(f'rt::bytes::buf_copy({b.c if b.k=="mref" else "&mut "+b.c}, {s.rv(q[0]).c}, {s.borrow(q[1],t or ("slice",el(s,b)))}, {s.rv(q[2]).c}, {s.rv(q[3]).c})',UNIT)
    def bufcopy_fn(s,e,x): b=s.ex(e.args[0].e);s.mark(b);return bufcopy(s,b,e.args[1:],('slice',U8) if 'str' in e.f.name else None)
    STDFN['std.buf.copy_from_str']=STDFN['std.buf.copy_from_slice']=bufcopy_fn
    @m('Vec','copy_from_slice','copy_from_str')
    def _(s,b,e,x):
        if isbuf(b): s.mark(b);return bufcopy(s,b,e.args)
        return METHOD[('Bytes','copy_from_slice')](s,b,e,x)
    @m(ALL,'slice_mut','slice_u8_mut')
    def _(s,b,e,x):
        p,q=rng(s,e,0,1)
        if q==s.par(b,95)+'.len()': q=''
        return R(sliced(s.par(b,95),p,q,'&mut '),('slice',el(s,b)),'mref',90)
    @m('Vec','slice')
    def _(s,b,e,x):
        if type(b.t).__name__=='BufT': return METHOD[('Vec','slice_u8')](s,b,e,x)
        p,q=rng(s,e,0,1);return R(f'{s.par(b,95)}[{p}..{q}].to_vec()',b.t)
    @m('Bytes','view_span')
    def _(s,b,e,x): return R(f'{s.w.rpath("std.Vec.view_span")}({s.borrow(b,("slice",U8))}, {s.rv(s.ex(e.args[0].e)).c})',('slice',U8))
    @m(VB,'clear')
    def _(s,b,e,x): return R(s.par(b,95)+'.clear()',UNIT)
    @m('str','clear')
    def _(s,b,e,x): return R(s.par(b,95)+'.clear()',UNIT)
    @m(VB,'reserve')
    def _(s,b,e,x):
        q=s.rv(s.ex(e.args[0].e,U64)).c;c=b.c if b.k=="mref" else "&mut "+s.par(b,90);f="bytes" if b.t==BYTES else "buf"
        return R(f'{{ let spare__ = {q}; {f}_reserve({c}, spare__) }}' if b.c in q else f'{f}_reserve({c}, {q})',UNIT)
    @m(VB,'truncate')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.{e.f.name}({s.asus(s.ex(e.args[0].e,U64))})',UNIT)
    @m('Bytes','resize')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.resize({s.asus(s.ex(e.args[0].e,U64))}, {s.rv(s.ex(e.args[1].e,U8)).c})',UNIT)
    @m(VB,'cap')
    def _(s,b,e,x): return R(s.par(b,95)+'.capacity() as u64',U64,'val',80,us=s.par(b,95)+'.capacity()')
    @m('Bytes','byte')
    def _(s,b,e,x): return R(f'{s.par(b,95)}[{s.asus(s.ex(e.args[0].e,U64))}]',U8,'place')
    @m('str','byte')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.as_bytes()[{s.asus(s.ex(e.args[0].e,U64))}]',U8,'place')
    @m('Bytes','set')
    def _(s,b,e,x): return R(f'{s.par(b,95)}[{s.asus(s.ex(e.args[0].e,U64))}] = {s.rv(s.ex(e.args[1].e,U8)).c}',UNIT,'val',5)
    for w in('u16','u32','u64'):
        for en in('be','le'):
            def mk(w,en):
                def put(s,b,e,x):
                    i,v=s.rv(s.ex(e.args[0].e,U64)).c,s.rv(s.ex(e.args[1].e,P(w))).c;to=s.coerce_arg(b,"mut",("slice",U8))
                    # `b.put_u32_le(at, b.len() - at)`: the numbers are read before the buffer is lent
                    if any(re.search(r'(?<![\w.])'+re.escape(b.c.strip('(&*)'))+r'(?!\w)',q) for q in(i,v)): return R(f'{{ let at__ = {i}; let item__ = {v}; store_{w}_{en}({to}, at__, item__) }}',UNIT)
                    return R(f'store_{w}_{en}({to}, {i}, {v})',UNIT)
                def push(s,b,e,x):
                    q=s.rv(s.ex(e.args[0].e,P(w)));c=q.c+(w if q.lit and not q.c.endswith(w) else '')
                    return R(f'rt::push_bytes({mutb(s,b)}, &{s.par(R(c,q.t,"val",q.p),95)}.to_{en}_bytes())',UNIT)
                METHOD[('Bytes',f'put_{w}_{en}')]=put;METHOD[('Bytes',f'push_{w}_{en}')]=push
            mk(w,en)
    def bufcopy(s,b,args):
        q=[s.ex(z.e,t) for z,t in zip(args,[U64,('slice',U8),U64,U64])]
        return R(f'rt::bytes::buf_copy({b.c if b.k=="mref" else "&mut "+b.c}, {s.rv(q[0]).c}, {s.borrow(q[1],("slice",U8))}, {s.rv(q[2]).c}, {s.rv(q[3]).c})',UNIT)
    # That of a `buf` goes on into its room and makes it longer. Those of `Bytes` and `Vec` stop at the length.
    def bufcopy_fn(s,e,x): b=s.ex(e.args[0].e);s.mark(b);return bufcopy(s,b,e.args[1:])
    STDFN['std.buf.copy_from_str']=bufcopy_fn
    @m('Bytes','copy_from_slice','copy_from_str')
    def _(s,b,e,x):
        if type(b.t).__name__=='BufT': s.mark(b);return bufcopy(s,b,e.args)
        q=[s.ex(z.e,t) for z,t in zip(e.args,[U64,('slice',U8),U64,U64])]
        return R(f'copy_bytes({s.coerce_arg(b,"mut",("slice",U8))}, {s.rv(q[0]).c}, {s.borrow(q[1],("slice",U8))}, {s.rv(q[2]).c}, {s.rv(q[3]).c})',UNIT)
    @m(ALL,'copy_within')
    def _(s,b,e,x):
        q=[s.ex(z.e,U64) for z in e.args]
        if isbuf(b): return R(f'rt::bytes::buf_copy_within({b.c if b.k=="mref" else "&mut "+b.c}, {s.rv(q[0]).c}, {s.rv(q[1]).c}, {s.rv(q[2]).c})',UNIT)
        return R(f'copy_within({s.coerce_arg(b,"mut",("slice",el(s,b)))}, {s.rv(q[0]).c}, {s.rv(q[1]).c}, {s.rv(q[2]).c})',UNIT)
    @m('Bytes','consume')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.drain(..{s.asus(s.ex(e.args[0].e,U64))})',UNIT)
    @m('Bytes','into_vec','into_buf')
    def _(s,b,e,x): return R(b.c,P('Vec',U8),'val')
    @m(('Bytes','slice'),'to_str')
    def _(s,b,e,x): return R(f'bytes_to_str({s.borrow(b,("slice",U8))})',STR,fal=P('Malformed'))
    @m(('slice','Vec','Bytes'),'to_vec')
    def _(s,b,e,x): return R(s.par(b,95)+'.to_vec()',P('Vec',el(s,b)))
    @m(('slice','Vec','Bytes'),'fill')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.fill({s.rv(s.ex(e.args[0].e,el(s,b))).c})',UNIT)
    @m(('slice','Vec','Bytes'),'eq')
    def _(s,b,e,x):  # `a.eq(b)` of bytes is `std.bytes.eq(a, b)`
        t=b.t[1] if b.t and b.t[0]=='view' else b.t
        if not s.tests and (t==BS or t[0]=='path' and (t[1]=='Bytes' or t[1]=='Vec' and t[2] and t[2][0]==U8)):
            s.w.used.add('std.bytes.eq');return R(f'rt::bytes::eq({s.borrow(b,BS)}, {s.borrow(s.ex(e.args[0].e,BS),BS)})',BOOL)
        return listeq(s,b,e,x)
    def listeq(s,b,e,x):
        t=('slice',el(s,b));q=s.ex(e.args[0].e,t)
        if q.t and q.t[0]=='arr' and q.c.startswith('['): q=R('&'+q.c,t,'val',90)
        return R(f'{s.borrow(b,t)} == {s.borrow(q,t)}',BOOL,'val',40)
    @m(('slice','Vec','Bytes'),'starts_with','ends_with')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.{e.f.name}({s.borrow(s.ex(e.args[0].e,("slice",U8)),("slice",U8))})',BOOL)
    @m('str','starts_with','ends_with','contains')
    def _(s,b,e,x):
        pat=(pattern(s,s.strarg(e.args[0].e)) if os.environ.get('B2R_STRICT_SOURCE')=='1'
             else s.plain(e.args[0].e))
        return R(f'{s.par(b,95)}.{e.f.name}({pat})',BOOL)
    @m('str','push','push_str')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.push_str({s.borrow(s.strarg(e.args[0].e),STR)})',UNIT)
    @m(('slice','Vec'),'contains')
    def _(s,b,e,x):
        q=s.ex(e.args[0].e,el(s,b))
        if el(s,b)==STR: return R(f'{s.par(b,95)}.iter().any(|item__| item__ == {q.c if q.lit or q.k in("ref","mref") else "&"+s.par(q,90)})',BOOL)
        return R(f'{s.par(b,95)}.contains({q.c if q.k in("ref","mref") else "&"+s.par(q,90)})',BOOL)
    def trap(e): return not getattr(e,'handled',False)
    @m('Vec','pop','pop_linear')
    def _(s,b,e,x):
        if trap(e): return R(f'{s.par(b,95)}.pop().expect("pop of an empty buffer")',el(s,b))
        return R(f'{s.par(b,95)}.pop().ok_or(NotFound {{}})',el(s,b),fal=P('NotFound'))
    @m('Vec','try_pop')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.pop()',P('Option',el(s,b)))
    @m('Vec','remove','swap_remove')
    def _(s,b,e,x):
        if trap(e): return R(f'{s.par(b,95)}.{e.f.name}({s.asus(s.ex(e.args[0].e,U64))})',el(s,b))
        return R(f'{e.f.name}_at({b.c if b.k=="mref" else "&mut "+s.par(b,90)}, {s.rv(s.ex(e.args[0].e,U64)).c})',el(s,b),fal=P('NotFound'))
    @m('Vec','remove_copy')
    def _(s,b,e,x): return R(f'remove_at({b.c if b.k=="mref" else "&mut "+s.par(b,90)}, {s.rv(s.ex(e.args[0].e,U64)).c})',el(s,b),fal=P('NotFound'))
    @m('Vec','insert','insert_copy')
    def _(s,b,e,x):
        if trap(e): return R(f'{s.par(b,95)}.insert({s.asus(s.ex(e.args[0].e,U64))}, {s.own(s.ex(e.args[1].e,el(s,b)),el(s,b))})',UNIT)
        return R(f'insert_at({b.c if b.k=="mref" else "&mut "+s.par(b,90)}, {s.rv(s.ex(e.args[0].e,U64)).c}, {s.own(s.ex(e.args[1].e,el(s,b)),el(s,b))})',UNIT,fal=P('NotFound'))
    @m(('slice','Vec'),'get')
    def _(s,b,e,x):
        if trap(e): q=R(f'{s.par(b,95)}[{s.asus(s.ex(e.args[0].e,U64))}]',el(s,b),'place');q.root=b.root or b.name;return q
        i=s.asus(s.ex(e.args[0].e,U64));cp=s.cp(el(s,b));s.need_clone(el(s,b)) if not cp else 0
        return R(f'{s.par(b,95)}.get({i}).{"copied" if cp else "cloned"}().ok_or(NotFound {{}})',el(s,b),fal=P('NotFound'))
    @m(('slice','Vec'),'get_cloned')
    def _(s,b,e,x):
        i=s.asus(s.ex(e.args[0].e,U64));cp=s.cp(el(s,b));s.need_clone(el(s,b)) if not cp else 0
        return R(f'{s.par(b,95)}.get({i}).{"copied" if cp else "cloned"}()',P('Option',el(s,b)))
    @m(('slice','Vec'),'get_view')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.get({s.asus(s.ex(e.args[0].e,U64))})',P('Option',('view',el(s,b))))
    @m(('slice','Vec'),'swap')
    def _(s,b,e,x):
        i,j=(s.asus(s.ex(q.e,U64)) for q in e.args);c=s.par(b,95)
        if b.t and b.t[0]=='path' and re.search(r'(?<![\w.])'+re.escape(b.c)+r'\b',i+' '+j): return R(f'{{ let (i__, j__) = ({i}, {j}); {c}.swap(i__, j__) }}',UNIT)
        return R(f'{c}.swap({i}, {j})',UNIT)
    @m('Vec','set')
    def _(s,b,e,x):
        if trap(e): return R(f'{s.par(b,95)}[{s.asus(s.ex(e.args[0].e,U64))}] = {s.own(s.ex(e.args[1].e,el(s,b)),el(s,b))}',UNIT,'val',5)
        i=s.rv(s.ex(e.args[0].e,U64)).c;v=s.own(s.ex(e.args[1].e,el(s,b)),el(s,b));to=b.c if b.k=='mref' else '&mut '+b.c
        # the new item may read the list
        if re.search(r'(?<![\w.])'+re.escape(b.c.strip('(&*'))+r'\b',v): return R(f'{{ let at__ = {i}; let item__ = {v}; set_at({to}, at__, item__) }}',UNIT,fal=P('NotFound'))
        return R(f'set_at({to}, {i}, {v})',UNIT,fal=P('NotFound'))
    @m(('slice','Vec'),'reverse')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.reverse()',UNIT)
    @m('Vec','retain')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.retain({s.closure(e.args[0].e,("fn",[("",("view",el(s,b)))],BOOL,None))})',UNIT)
    @m('str','as_str','view_of_str')
    def _(s,b,e,x): return R(s.borrow(b,STR),STR,'ref')
    @m('str','trim')
    def _(s,b,e,x): return trimmed(s,b)
    # Option / Result
    @m(('Option','Result'),'is_some','is_none','is_ok','is_err')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.{e.f.name}()',BOOL)
    @m('Result','ok')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.ok()',P('Option',b.t[2][0]))
    @m('Result','err')
    def _(s,b,e,x): return R(f'{s.par(b,95)}.err()',P('Option',b.t[2][1]))
    @m(('Option','Result'),'unwrap_or')
    def _(s,b,e,x): t=b.t[2][0];return R(f'{s.par(b,95)}.unwrap_or({s.own(s.ex(e.args[0].e,t),t)})',t)
    # std types with plain fields
    @m('Stat','file_id')
    def _(s,b,e,x): return R(s.par(b,95)+'.file_id()',P('Option',P('FileId')))
    @m('any','cmp')
    def _(s,b,e,x): q=s.ex(e.args[0].e,b.t);return R(f'{s.par(b,95)}.cmp({q.c if q.k in("ref","mref") else "&"+s.par(q,90)})',P('Ordering'))
    # static constructors
    def new(tn,n):
        def d(f): METHOD[(tn,'new:'+n)]=f;return f
        return d
    @new('Bytes','new')
    def _(s,e,x): return R('Bytes::new()',BYTES)
    @new('Bytes','with_capacity')
    def _(s,e,x): return R(f'Bytes::with_capacity({s.asus(s.ex(e.args[0].e,U64))})',BYTES)
    @new('Bytes','zeroed')
    def _(s,e,x): return R(f'vec![0; {s.asus(s.ex(e.args[0].e,U64))}]',BYTES)
    @new('Bytes','from_vec')
    def _(s,e,x): return R(s.ex(e.args[0].e,P('Vec',U8)).c,BYTES,'val')
    @new('Vec','new')
    def _(s,e,x): return R('Vec::new()',x or P('Vec',s.w.norm(e.targs[0]) if e.targs else None))
    @new('Vec','new_linear')
    def _(s,e,x): return R('Vec::new()',x or P('Vec',s.w.norm(e.targs[0]) if e.targs else None))
    @new('Box','new')
    def _(s,e,x):
        t=x[2][0] if x and x[0]=='path' and x[1]=='Box' and x[2] else None
        r=s.ex(e.args[0].e,t);return R(f'Box::new({r.c})',P('Box',t or r.t))
    @new('Vec','with_capacity_u8')
    def _(s,e,x): return R(f'Vec::with_capacity({s.asus(s.ex(e.args[0].e,U64))})',P('Vec',U8))
    @new('Vec','with_capacity')
    def _(s,e,x): return R(f'Vec::with_capacity({s.asus(s.ex(e.args[0].e,U64))})',x or P('Vec',s.w.norm(e.targs[0]) if e.targs else None))
    @new('Vec','one')
    def _(s,e,x):
        t=x[2][0] if x and x[0]=='path' and x[1]=='Vec' and x[2] else s.w.norm(e.targs[0]) if e.targs else None
        r=s.ex(e.args[0].e,t);return R(f'vec![{s.own(r,t or r.t) if (t or r.t) else r.c}]',P('Vec',t or r.t))
    @new('Vec','filled')
    def _(s,e,x):
        t=(x[2][0] if x and x[0]=='path' and x[1]=='Vec' else None) or (s.w.norm(e.targs[0]) if e.targs else None)
        r=s.ex(e.args[1].e,t);u=t or r.t
        # Blood asks the system for zeroed memory when the value is all zeros, so pages that nothing writes are never made. `vec!`
        # does so for numbers, but writes every item of a struct.
        if u and u[0]=='path' and u[1] in s.w.user and s.cp(u) and s.w.allzero(e.args[1].e) and __import__('b2r').CONF.zeroed:
            return R(f'/* SAFETY: `{u[1]}` has only numbers and `bool`s, and all of them are zero. */ unsafe {{ rt::zeroed({s.own(r,u)}, {s.asus(s.ex(e.args[0].e,U64))}) }}',P('Vec',u))
        return R(f'vec![{s.own(r,t) if t else r.c}; {s.asus(s.ex(e.args[0].e,U64))}]',P('Vec',u))

def PRIMCALL(s,b,tn,n,e,x):
    b=s.rv(b);w=re.match(r'to_([uif]\d+)$',n)
    if w:
        t=w.group(1)
        if b.lit and b.t and b.t[0]=='path' and not re.search(r'[a-z]\d+$',b.c) and tn!=t and tn[0]!='f': b=R(b.c+tn,b.t)
        if n=='to_f64' and tn=='f64': return b
        r=R(s.par(b,80)+' as '+t,P(t),'val',80)
        if r.c.startswith('-'): r=R(f'({b.c}) as {t}',P(t),'val',80)
        return r
    if n in('to_i32_sat','to_u32_sat'): return R(s.par(b,80)+' as '+n[3:6],P(n[3:6]),'val',80)
    if tn=='str': return None
    me=P(tn);bc=s.par(b,95)
    if b.lit and re.match(r'-?[\d._]+(e[-+]?\d+)?$',b.c) or b.lit and tn in INTS and re.match(r'0[xbo][\da-fA-F_]+$',b.c): bc=b.c+tn
    if bc.startswith('-'): bc=f'({bc})'  # `-1i8.reverse_bits()` would be `-(1i8.reverse_bits())`
    elif tn[0]=='f' and re.match(r'^[\d.\s/()*+-]+$',bc): bc=re.sub(r'(\d+\.\d+)',r'\1_'+tn,bc,count=1)
    ar=[s.ex(q.e,me) for q in e.args];ac=[s.rv(q).c for q in ar]
    if n=='black_box': return R(f'std::hint::black_box({bc})',me)
    if n in MATH and tn in('f64','f32'): return R(f'rt::math::{"single::" if tn=="f32" else ""}{n}({", ".join([b.c if b.p<90 else bc,*ac])})',me)
    if n in('min','max') and tn in('f64','f32'): return R(f'rt::{tn}_{n}({b.c if b.p<90 else bc}, {ac[0]})',me)  # Rust leaves the sign of the lesser of 0.0 and -0.0 open
    if n in('wrapping_add','wrapping_sub','wrapping_mul','saturating_add','saturating_sub','saturating_mul','min','max','copysign'):
        return R(f'{bc}.{n}({ac[0]})',me)
    if n in('rotate_left','rotate_right'):
        return R(f'{bc}.{n}({s.cast(ar[0],"u32").c})',me)
    # division fails in two ways and is left to the function of std
    if n in('checked_add','checked_sub','checked_mul'):
        return R(f'{bc}.{n}({ac[0]}).ok_or(Overflow {{}})',me,fal=P('Overflow'))
    if n=='checked_neg': return R(f'{bc}.checked_neg().ok_or(Overflow {{}})',me,fal=P('Overflow'))
    if n in('is_nan','is_infinite','is_finite'): return R(f'{bc}.{n}()',BOOL)
    if n in('leading_zeros','trailing_zeros','count_ones','popcount'):
        return R(f'{bc}.{ {"popcount":"count_ones"}.get(n,n)}() as {tn}',me,'val',80)
    if n in('swap_bytes','abs','trunc','floor','ceil','sqrt','round','reverse_bits','wrapping_neg'):
        return R(f'{bc}.{n}()',me)
    if n=='to_bits': return R(f'{bc}.to_bits()',P('u64' if tn=='f64' else 'u32'))
    if n=='cmp': return R(f'{bc}.cmp(&{s.par(s.rv(ar[0]),90)})',P('Ordering'))
    if n=='mul_hi': return R(f'mul_hi({b.c}, {ac[0]})',me)
    d=s.w.fn.get(f'std.{tn}.{n}')
    if f'std.{tn}.{n}' in STDFN: return STDFN[f'std.{tn}.{n}'](s,N('call',f=e.f,targs=[],args=[N('arg',mode='',name=None,e=N('done',r=b,line=e.line))]+list(e.args),line=e.line),x)
    if d: return R(f'{s.w.rpath(f"std.{tn}.{n}")}({", ".join([bc]+ac)})',s.w.norm(d.ret),fal=mkun([s.w.norm(t) for t in d.fails]) if d.fails else None)
    if n=='hash': return R(f'rt::Hash::hash(&{bc})',P('u64'))
    if n=='show': return METHOD[('any','show')](s,b,e,x)
    s.warn(f'prim method: {tn}.{n}',e.line)
    return R(f'{bc}.{n}({", ".join(ac)})',None)

def SIMDCALL(s,w,n,e,x,recv=None):
    """`std.simd` is `heme_simd`: loads and stores with their offsets, everything else a method of the vector."""
    a=e.args;at=lambda q:s.asus(s.ex(q.e,U64))
    if recv is None:
        el,k=re.match(r'([a-z]+\d*)x(\d+)$',w).groups();T={'u8':'U8','i8':'I8','i16':'I16','u16':'U16','u32':'U32','i32':'I32','bool':'M8'}.get(el)
        if not T: s.warn(f'simd: {w}',e.line);return R(f'todo_simd!()',x)
        T+='x'+k;L=P(T);E=P(el)
        if n=='splat': return R(f'{T}::splat({s.rv(s.ex(a[0].e,E)).c})',L)
        if n in('load','load_slice') : return R(f'{T}::{"load_bytes" if T[:3] in("U32","U16","I16","I32") and n=="load" else "load"}({s.borrow(s.ex(a[0].e,("slice",U8 if n=="load" else E)),("slice",U8 if n=="load" else E))}, {at(a[1])})',L)
        if n=='load_tail': return R(f'{T}::load_tail({s.borrow(s.ex(a[0].e,("slice",U8)),("slice",U8))}, {at(a[1])}, {s.rv(s.ex(a[2].e,U8)).c})',L)
        if n=='from_array': return R(f'{T}::from_array({s.rv(s.ex(a[0].e,("arr",E,N("int",v=k,suf=None)))).c})',L)
        if n=='widen_u8': return R(f'{T}::widen({s.rv(s.ex(a[0].e,P("U8x"+k))).c})',L)
        if n=='alignr':
            q=s.ex(a[2].e);return R(f'{T}::alignr::<{re.sub("u32$","",q.c)}>({s.rv(s.ex(a[0].e,L)).c}, {s.rv(s.ex(a[1].e,L)).c})',L)
        if n=='select': recv=s.ex(a[0].e);wide='.widen()' if recv.t and recv.t[1][:2]=='M8' and T[:3] in('I16','U16') else '';return R(f'{s.par(recv,95)}{wide}.select{"_u16" if T[:3]=="U16" else ""}({s.rv(s.ex(a[1].e,L)).c}, {s.rv(s.ex(a[2].e,L)).c})',L)
        recv=s.ex(a[0].e,L);a=a[1:]
    recv=s.rv(recv);T=recv.t[1] if recv.t else '';L=recv.t;c=s.par(recv,95);k=T.split('x')[-1]
    if n=='store' and T[:4]=='U32x': return R(f'{c}.store_bytes({s.coerce_arg(s.ex(a[0].e,("slice",U8)),"mut",("slice",U8))}, {at(a[1])})',UNIT)
    if n=='store' and T[:3] in('U32','U16','I16','I32'): return R(f'{c}.store_bytes({s.coerce_arg(s.ex(a[0].e,("slice",U8)),"mut",("slice",U8))}, {at(a[1])})',UNIT)
    if n in('store','store_slice') and (n=='store_slice' or T[:2]in('U8','I8')):
        E=P({'I8':'i8','I16':'i16','U16':'u16','U32':'u32','I32':'i32'}.get(T.split('x')[0],'u8'));E=U8 if n=='store' else E
        return R(f'{c}.store({s.coerce_arg(s.ex(a[0].e,("slice",E)),"mut",("slice",E))}, {at(a[1])})',UNIT)
    if n in('wrapping_add','wrapping_sub','wrapping_mul'): return R(f'{s.par(recv,65)} { {"add":"+","sub":"-","mul":"*"}[n[9:]]} {s.par(s.rv(s.ex(a[0].e,L)),66)}',L,'val',65)
    if n=='bitmask': return R(f'{c}.bitmask()',P('u64' if k=='64' else 'u32'))
    if n in('any','all'): return R(f'{c}.{n}()',BOOL)
    if n=='lane': return R(f'{c}.to_array()[{at(a[0])}]',P({'U8':'u8','I8':'i8','I16':'i16','U16':'u16','U32':'u32','I32':'i32'}.get(T.split('x')[0],'bool')))
    if n=='to_array': return R(f'{c}.to_array()',('arr',P({'U8':'u8','I8':'i8','I16':'i16','U16':'u16','U32':'u32','I32':'i32'}.get(T.split('x')[0],'bool')),N('int',v=k,suf=None)))
    if n=='madd': return R(f'{c}.madd({s.rv(s.ex(a[0].e,L)).c})',P('I32x'+str(int(k)//2)))
    if n=='reduce_add' and T[:3]=='I16': return R(f'rt::sum_i16({recv.c})',P('i16'))
    if n=='reduce_add': return R(f'{c}.reduce_add()',P('u8' if T[:2]=='U8' else 'u32'))
    if n=='select_u8': return R(f'{c}.select_u8({", ".join(s.rv(s.ex(q.e,U8)).c for q in a)})',P('U8x'+k))
    if n in('sat_add','sat_sub','min','max','swizzle','and_not'): return R(f'{c}.{n}({s.rv(s.ex(a[0].e,L)).c})',L)
    if n=='rotate_left' and T[:3]=='U32': n=s.rv(s.ex(a[0].e,P('u32')));return R(f'{c}.rotate_left({n.c if n.lit and int(re.sub("u32$","",n.c).replace("_",""),0)<32 else s.par(n,71)+" % 32"})',L)
    if n in('popcount','to_ascii_lower'): return R(f'{c}.{n}()',L)
    if n=='in_range': return R(f'{c}.in_range({", ".join(s.rv(s.ex(q.e,U8)).c for q in a)})',P('M8x'+k))
    s.warn(f'simd: {T}.{n}',e.line);return R('todo_simd!()',x)

# ------- functions of std that its own tests call
# ------- functions of std that its own tests call
def more():
    BS=('slice',U8)
    def a(s,e,i,t=None): q=e.args[i].e;return q if isinstance(q,R) else s.ex(q,t)
    def lent(s,r): s.mark(r);return r.c if r.k=='mref' else '&mut '+s.par(r,90)
    def recv(s,r): s.mark(r);return s.par(r,95)
    # These two have a body in Blood.
    for n in('std.text.ascii_lower_str','std.text.repeat'): STDFN.pop(n,None)
    def slnew(s,e,x,first=STDFN.get('std.slice.new')):
        # the type of the items is always written: `volatile_zero` and others depend on it
        if e.targs and first: return first(s,e,x)
        q=s.rv(a(s,e,1,s.w.norm(e.targs[0]) if e.targs else x[1] if x and x[0]=='slice' else None))
        t=s.w.norm(e.targs[0]) if e.targs else q.t if q.t and q.t[0]!='int' else x[1] if x and x[0]=='slice' else None
        if t is None: s.warn('slice.new: type of the items',e.line);return R('todo_slice!()',UNIT)
        return R(f'&mut rt::filled::<{s.ty(t)}>({q.c}, {s.rv(s.ex(e.args[0].e,U64)).c})[..]',('slice',t),'mref',90)
    STDFN['std.slice.new']=slnew  # replaces
    STDFN['std.text.clear']=lambda s,e,x:R(f'{recv(s,a(s,e,0))}.clear()',UNIT)
    STDFN['std.text.byte']=lambda s,e,x:R(f'{s.par(a(s,e,0,STR),95)}.as_bytes()[{s.asus(a(s,e,1,U64))}]',U8,'place')
    STDFN['std.text.zeroize']=lambda s,e,x:R(f'rt::text_zeroize({lent(s,a(s,e,0))})',UNIT)
    STDFN['std.text.reserve']=lambda s,e,x:R(f'rt::text_reserve({lent(s,a(s,e,0))}, {s.rv(a(s,e,1,U64)).c})',UNIT)
    STDFN['std.rt.str_cap']=lambda s,e,x:R(f'rt::str_cap(&{s.par(a(s,e,0,STR),90)})',U64)
    STDFN['std.rt.str_equal']=lambda s,e,x:R(f'{s.borrow(a(s,e,0,STR),STR)} == {s.borrow(a(s,e,1,STR),STR)}',BOOL,'val',40)
    STDFN['Vec.zeroed_u8']=STDFN['std.Vec.zeroed_u8']=lambda s,e,x:R(f'vec![0u8; {s.asus(a(s,e,0,U64))}]',P('Vec',U8))
    for w in('u8','u16','u32'):
        for n in('carrying_add','borrowing_sub'):
            STDFN[f'std.{w}.{n}']=lambda s,e,x,w=w,n=n:R(f'rt::{n}_in::<{w}>({s.rv(a(s,e,0,P(w))).c}, {s.rv(a(s,e,1,P(w))).c}, {s.rv(a(s,e,2,BOOL)).c})',('tup',[P(w),BOOL]))
    # A callback that fails stops these; the methods of Rust have no way to.
    def failing(c):
        import b2r
        return any(n.k in('q','fail','tryx') for n in b2r.walk(c))
    def fallible(n):
        old=METHOD.get(('Vec',n))
        def f(s,b,e,x):
            if e.args and (e.args[0].e.k!='closure' or failing(e.args[0].e)) or old is None:
                d=s.w.fn['std.Vec.'+n];s.mark(b);b2=R(b.c,b.t,b.k,b.p)
                cs,rt,fal,m=s.callsig(d,[N('arg',mode='mut',name=None,e=b)]+list(e.args),e,x)
                r=R(f'{s.w.rpath("std.Vec."+n)}({", ".join(cs)})',rt,fal=fal)
                if fal==('path','Infallible',[]): return s.retkind(r,d)
                return r
            return old(s,b,e,x)
        return f
    for n in('retain','dedup_by'): METHOD[('Vec',n)]=fallible(n)  # replaces
    OR=P('Ordering')
    STDFN['std.Ordering.then']=lambda s,e,x:R(f'{s.par(s.rv(a(s,e,0,OR)),95)}.then({s.rv(a(s,e,1,OR)).c})',OR)
    def _raw(s,e,x):
        b=s.ex(e.args[0].e);s.mark(b)
        return R(f'&mut {s.par(b,95)}[{s.asus(a(s,e,1,U64))}..{s.asus(a(s,e,2,U64))}]',('slice',s.elem(b.t)),'mref',90)
    STDFN['std.vec_slice_mut_raw']=_raw
    # the same, called on a value
    def on(tn,n,full,mut=False):
        def f(s,b,e,x):
            if mut: s.mark(b)
            return STDFN[full](s,N('call',f=N('dot',e=N('name',v='std',line=e.line),name=n,line=e.line),targs=e.targs,args=[N('arg',mode='mut' if mut else '',name=None,e=b)]+list(e.args),line=e.line),x)
        METHOD[(tn,n)]=f
    for n in('zeroize','reserve'): on('str',n,'std.text.'+n,True)
    for w in('u8','u16','u32','u64'):
        for n in('carrying_add','borrowing_sub'):
            if w!='u64': on(w,n,f'std.{w}.{n}')
    for w in('u8','u16','u32','i8','i16','i32','i64','u64'): on(w,'black_box',f'std.{w}.black_box')
    for n in('carrying_add','borrowing_sub'): on('u64',n,'std.u64.'+n)
    for w in('f32','f64'):
        STDFN[f'std.{w}.cmp']=lambda s,e,x,w=w:R(f'rt::{w}_cmp({s.rv(a(s,e,0,P(w))).c}, {s.rv(a(s,e,1,P(w))).c})',P('Ordering'));on(w,'cmp',f'std.{w}.cmp')
    for w,k in(('u8',8),('u16',16),('u32',32)):
        STDFN[f'std.{w}.mul_hi']=lambda s,e,x,w=w,k=k:R(f'((u64::from({s.rv(a(s,e,0,P(w))).c}) * u64::from({s.rv(a(s,e,1,P(w))).c})) >> {k}) as {w}',P(w),'val',80);on(w,'mul_hi',f'std.{w}.mul_hi')
    def _drw(s,b,e,x):
        d=s.w.fn['std.u64.div_rem_wide'];cs,rt,fal,m=s.callsig(d,[N('arg',mode='',name=None,e=b)]+list(e.args),e,x)
        return R(f'{s.w.rpath("std.u64.div_rem_wide")}({", ".join(cs)})',rt,fal=fal)
    METHOD[('std.u64.Wide','div_rem_wide')]=METHOD[('Wide','div_rem_wide')]=_drw
    for n,rt_,ps in(('push_hex_decoded','rt::bytes_::push_hex_decoded',[STR]),('truncate_zeroize','rt::bytes_::truncate_zeroize',[U64]),('zeroize','rt::bytes_::zeroize',[])):
        def f(s,b,e,x,n=n,rt_=rt_,ps=ps):
            c=[lent(s,b)]+[s.borrow(s.ex(q.e,t),t) if t==STR else s.rv(s.ex(q.e,t)).c for q,t in zip(e.args,ps)]
            return R(f'{rt_}({", ".join(c)})',U64 if n=='push_hex_decoded' else UNIT,fal=P('Malformed') if n=='push_hex_decoded' else None)
        METHOD[('Vec',n)]=f
    _oc=STDFN.get('std.Ord.cmp') or STDFN.get('Ord.cmp')
    def ordcmp(s,e,x):
        r=a(s,e,0);w=r.t[1] if r.t and r.t[0]=='path' else None
        if w in('f32','f64') or r.t and r.t[0]=='view' and r.t[1][1] in('f32','f64'): return STDFN[f'std.{w}.cmp'](s,e,x)
        return _oc(s,e,x)
    if _oc: STDFN['std.Ord.cmp']=STDFN['Ord.cmp']=ordcmp  # replaces
    def trapping(msg):
        def f(s,e,x):
            c=e.args[-1].e;cl=s.closure(c,None) if c.k=='closure' else f'|| {{ {s.ex(c).c}(); }}'
            return R(f'rt::testing::expect_trap_msg({s.borrow(a(s,e,0,STR),STR)}, {cl})' if msg else f'rt::testing::expect_trap({cl})',UNIT)
        return f
    for r in('test','r#test'): STDFN[f'std.{r}.expect_trap_msg']=trapping(True);STDFN[f'std.{r}.expect_trap']=trapping(False)
    if ('Bytes','into_str') in METHOD: METHOD[('Vec','into_str')]=METHOD[('Bytes','into_str')]
    STDFN['std.u64.clmul']=lambda s,e,x:R(f'rt::clmul_u64({s.rv(a(s,e,0,U64)).c}, {s.rv(a(s,e,1,U64)).c})',U64);on('u64','clmul','std.u64.clmul')
    METHOD[('str','hash')]=lambda s,b,e,x:R(f'rt::Hash::hash({s.borrow(b,STR)})',U64)
    def comparing(n):
        old={k:METHOD.get((k,n)) for k in('slice','Vec')}
        def f(s,b,e,x):
            q=e.args[0].e;v=s.find(q.v) if q.k=='name' else None
            if v and v[0] and v[0][0]=='fn' and v[0][3]:
                d=s.w.fn['std.slice.'+n];cs,rt,fal,m=s.callsig(d,[N('arg',mode='mut',name=None,e=b)]+list(e.args),e,x)
                return s.retkind(R(f'{s.w.rpath("std.slice."+n)}({", ".join(cs)})',rt,fal=fal),d)
            return old['Vec' if b.t and b.t[0]=='path' else 'slice'](s,b,e,x)
        for k in old: METHOD[(k,n)]=f  # replaces
    def zeroed(s,b,e,x):
        d=s.w.fn['std.Vec.write_zeroed_u8'];cs,rt,fal,m=s.callsig(d,[N('arg',mode='mut',name=None,e=b)]+list(e.args),e,x)
        return s.retkind(R(f'rt::write_zeroed_u8({", ".join(cs)})',rt,fal=fal),d)
    METHOD[('Vec','write_zeroed_u8')]=METHOD[('Bytes','write_zeroed_u8')]=zeroed
    METHOD[('()','hash')]=lambda s,b,e,x:R('rt::Hash::hash(&())',U64)
    STDFN['Vec.with_capacity_default']=STDFN['std.Vec.with_capacity_default']=lambda s,e,x:R(f'Vec::with_capacity({s.asus(a(s,e,0,U64))})',x)
    def pushle(s,b,e,x): return R(f'rt::push_le({lent(s,b)}, {s.rv(s.ex(e.args[0].e,U64)).c}, {s.rv(s.ex(e.args[1].e,U64)).c})',UNIT)
    METHOD[('Vec','push_le')]=pushle
    def hashed(s,c):
        # In the hash of `Vec` itself, `Hash::hash(self)` would be that same function.
        return R(f'rt::Hash::hash({"self.as_slice()" if c=="self" and s.w.selfty and s.w.selfty[1]=="Vec" else c})',U64)
    METHOD[('any','hash')]=lambda s,b,e,x:hashed(s,b.c if b.k in("ref","mref") else s.borrow(b,b.t) if b.t and b.t[0] in("slice","arr","view") else "&"+s.par(b,95))
    STDFN['std.slice.hash']=lambda s,e,x:(lambda r:hashed(s,s.borrow(r,("slice",s.elem(r.t))) if r.t else r.c))(a(s,e,0))
    STDFN['std.slice.swap']=lambda s,e,x:R(f'{recv(s,a(s,e,0))}.swap({s.asus(a(s,e,1,U64))}, {s.asus(a(s,e,2,U64))})',UNIT)
    STDFN['std.rt.slice_eq_u8']=STDFN['std.bytes.eq']
    # Lists of bytes and `Bytes` are one type here.
    for n in('read_from_fd','read_at','read_from_borrowed_fd','read_from_fd_upto'):
        def f(s,b,e,x,n=n):
            d=s.w.fn['std.bytes.Bytes.'+n];cs,rt,fal,m=s.callsig(d,[N('arg',mode='mut',name=None,e=b)]+list(e.args),e,x)
            return R(f'{s.w.rpath("std.bytes.Bytes."+n)}({", ".join(cs)})',rt,fal=fal)
        METHOD[('Vec',n)]=METHOD.get(('Bytes',n)) or f
    _ws=METHOD.get(('Bytes','write_spare'))
    def spare(s,b,e,x):
        c=e.args[-1].e
        if c.k!='closure' or not failing(c): return _ws(s,b,e,x)
        d=s.w.fn['std.bytes.Bytes.write_spare'];cs,rt,fal,m=s.callsig(d,[N('arg',mode='mut',name=None,e=b)]+list(e.args),e,x)
        return s.retkind(R(f'rt::write_spare_or({", ".join(cs)})',rt,fal=fal),d)
    if _ws: METHOD[('Bytes','write_spare')]=spare  # replaces
    # `std.Vec.into_str([])`: an empty list has no type of its own.
    if ('Bytes','into_str') in METHOD: STDFN['std.Vec.into_str']=lambda s,e,x:METHOD[('Bytes','into_str')](s,s.ex(e.args[0].e,P('Vec',U8)),e,x)
    if ('Bytes','write_spare') in METHOD: METHOD[('Vec','write_spare_u8')]=METHOD[('Bytes','write_spare_u8')]=METHOD[('Bytes','write_spare')]
    # Rust's own take more instructions here, up to twice as many (rustfns.tsv); a stable sort of Rust takes fewer.
    def translated(full,old):
        def f(s,b,e,x):
            t=s.elem(b.t) if b.t else None
            if t is None or t in(P('f64'),P('f32')) or full.endswith('contains') and t==STR: return old(s,b,e,x)
            d=s.w.fn[full];cs,rt,fal,m=s.callsig(d,[N('arg',mode=d.params[0].mode,name=None,e=b)]+list(e.args),e,x)
            return s.retkind(R(f'{s.w.rpath(full)}({", ".join(cs)})',rt,fal=fal),d)
        return f
    METHOD[('Vec','contains')]=translated('std.Vec.contains',METHOD[('Vec','contains')])  # replaces
    METHOD[('Vec','into_empty')]=lambda s,b,e,x:R(f'rt::into_empty({s.own(s.taken(b),b.t)})',P('Result',UNIT,b.t))
    def exact(s,e,x):
        w=a(s,e,0);return R(f'rt::spare_write_exact_uninit({lent(s,w)}, {s.rv(a(s,e,1,U64)).c}, {s.closure(e.args[2].e,("fn",[("mut",BS)],UNIT,None))})',UNIT)
    STDFN['std.spare_write_exact_uninit']=STDFN['std.bytes.spare_write_exact_uninit']=exact
