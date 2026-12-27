"""Writes src/simd_*.blood: every operation of std.simd that the tools use, for every shape that they use."""
import os
D=os.path.dirname(os.path.abspath(__file__))+'/src'
SHAPES=[('u8',16),('u8',32),('u8',64),('i8',16),('i8',32),('i16',8),('i16',16),('u16',16),('i32',4),('i32',8),('i32',16),('u32',4),('u32',8)]
def edges(t):
    w=int(t[1:])
    if t[0]=='u': return [0,1,2,2**(w-1)-1,2**(w-1),2**(w-1)+1,2**w-2,2**w-1,65%2**w,90,91,64,97,122,47,16]
    return [0,1,-1,2**(w-1)-1,-2**(w-1),-2**(w-1)+1,2,-2,65,90,2**(w-1)-2,3,-3,100,-100,16]
def arr(t,n,step,off):
    V=edges(t); return '['+', '.join(str(V[(i*step+off)%len(V)]) for i in range(n))+']'
def shape(t,n):
    w=int(t[1:]); b=w//8; X=f'{t}x{n}'; S=f'std.simd.{X}'; T=f'simd<{t}, {n}>'; M=f'simd<bool, {n}>'; p=f'sx_{X}'; P=p.upper(); o=['namespace runcases','','// Written by mksimd.py.']
    c=[]   # lines of the case
    o.append(f'const {P}_A: [[{t}; {n}]; 4] = [{arr(t,n,1,0)}, {arr(t,n,3,1)}, {arr(t,n,5,2)}, {arr(t,n,7,3)}]')
    o.append(f'const {P}_B: [[{t}; {n}]; 4] = [{arr(t,n,1,0)}, {arr(t,n,1,1)}, {arr(t,n,3,4)}, {arr(t,n,5,7)}]')
    small=lambda k:'['+', '.join(str((i*k+1)%5+(1 if t[0]=='u' else 0)) for i in range(n))+']'
    o.append(f'const {P}_S: [{t}; {n}] = {small(1)}')
    o+=[f'fn {p}_out(v: {T}) -> Vec<u64> {{',f'    let a: [{t}; {n}] = {S}.to_array(v)','    let o: Vec<u64> = []',f'    for x in a {{ o.push({"x.to_u64()" if t[0]=="u" else "x.to_i64().to_u64()"}) }}','    o','}']
    ld=lambda x:f'{S}.from_array({x})'
    def two(nm,e,out='out',wrap=False,safe=False):
        if out=='mask':
            o.append(f'fn {p}_{nm}(a: {T}, b: {T}) -> [u64; 3] {{ let m = {e}; [m.bitmask(){"" if n==64 else ".to_u64()"}, if m.any() {{ 1 }} else {{ 0 }}, if m.all() {{ 1 }} else {{ 0 }}] }}')
            c.append(f'    for i in 0..4 {{ if r.on() {{ r.list({p}_{nm}({ld(P+"_A[i]")}, {ld(P+"_B[i]")})) }} }}'); return
        o.append(f'{"@overflow(wrap) " if wrap else ""}fn {p}_{nm}(a: {T}, b: {T}) -> {T} {{ {e} }}')
        if safe:
            c.append(f'    if r.on() {{ r.list({p}_out({p}_{nm}({ld(P+"_S")}, {ld(P+"_S")}))) }}')
            c.append(f'    if r.on() {{ r.list({p}_out({p}_{nm}({ld(P+"_A[1]")}, {ld(P+"_B[3]")}))) }}')   # an overflow in some lane
        else: c.append(f'    for i in 0..4 {{ if r.on() {{ r.list({p}_{out}({p}_{nm}({ld(P+"_A[i]")}, {ld(P+"_B[i]")}))) }} }}')
    def one(nm,e,out='out',wrap=False,ret=None):
        o.append(f'{"@overflow(wrap) " if wrap else ""}fn {p}_{nm}(a: {T}) -> {ret or T} {{ {e} }}')
        put=f'r.list({p}_out({p}_{nm}({ld(P+"_A[i]")})))' if out=='out' else f'r.{out}({p}_{nm}({ld(P+"_A[i]")}))'
        c.append(f'    for i in 0..4 {{ if r.on() {{ {put} }} }}')
    for nm,op in(('eq','=='),('ne','!='),('lt','<'),('le','<='),('gt','>'),('ge','>=')): two(nm,f'a {op} b','mask')
    two('lt_one',f'a < {S}.splat(65)','mask'); two('eq_lit','a == 65','mask')
    for nm,op in(('and','&'),('or','|'),('xor','^')): two(nm,f'a {op} b')
    one('not','~a')
    two('and_mask','(a < b) & (a > 1)','mask'); two('or_mask','(a < b) | (a == 1)','mask'); two('xor_mask','(a <= b) ^ (a == 1)','mask'); two('not_mask','!(a < b)','mask')
    for nm,op in(('add','+'),('sub','-'),('mul','*')):
        if w==8 and nm=='mul': continue
        two(nm+'_w',f'a {op} b',wrap=True); two(nm+'_t',f'a {op} b',safe=True)
    if (t,n)!=('u16',16): two('wadd',f'{S}.wrapping_add(a, b)'); two('wsub',f'{S}.wrapping_sub(a, b)'); two('min',f'{S}.min(a, b)'); two('max',f'{S}.max(a, b)')
    if t!='i32': two('sadd',f'{S}.sat_add(a, b)'); two('ssub',f'{S}.sat_sub(a, b)')
    two('select',f'{S}.select(a < b, a, b)'); two('select_m',f'let m = a == b; {S}.select(m, b, a)')
    o.append(f'fn {p}_radd(a: {T}) -> {t} {{ {S}.reduce_add(a) }}'); c.append(f'    for i in 0..4 {{ if r.on() {{ r.{"u" if t[0]=="u" else "i"}({p}_radd({ld(P+"_A[i]")}).to_{t[0]}64()) }} }}')
    if t in('u8','u16','u32'): one('popcount',f'{S}.popcount(a)')
    amounts=[0,1,w//2,w-1,w,w+1,2*w,127]
    for nm,op in(('shl','<<'),('shr','>>')):
        for wr in(True,False):
            f=f'{nm}_{"w" if wr else "t"}'; o.append(f'{"@overflow(wrap) " if wr else ""}fn {p}_{f}(a: {T}, k: {t}) -> {T} {{ a {op} k }}')
            c.append(f'    for k in [{", ".join(str(k)+t for k in amounts)}] {{ if r.on() {{ r.list({p}_out({p}_{f}({ld(P+"_A[1]")}, k))) }} }}')
        o.append(f'fn {p}_{nm}_c(a: {T}) -> {T} {{ a {op} 3 }}'); c.append(f'    if r.on() {{ r.list({p}_out({p}_{nm}_c({ld(P+"_A[2]")}))) }}')
        two(nm+'_v',f'a {op} (b & {S}.splat({w-1}))')
    # An amount that the source shows to be one number: a local, one of a tuple, a parameter of a private function.
    o.append(f'fn {p}_shr_let(a: {T}) -> {T} {{ let sh = {S}.splat({w//2}); a >> sh }}'); c.append(f'    for i in 0..4 {{ if r.on() {{ r.list({p}_out({p}_shr_let({ld(P+"_A[i]")}))) }} }}')
    o.append(f'fn {p}_shr_tup(a: {T}) -> {T} {{ let (lo, sh) = ({S}.splat(3), {S}.splat({w//2-1})); (a & lo) | (a >> sh) }}'); c.append(f'    for i in 0..4 {{ if r.on() {{ r.list({p}_out({p}_shr_tup({ld(P+"_A[i]")}))) }} }}')
    o.append(f'priv fn {p}_shr_arg(a: {T}, sh: {T}) -> {T} {{ a >> sh }}'); o.append(f'fn {p}_shr_par(a: {T}) -> {T} {{ let sh: {T} = {S}.splat({w//2}); {p}_shr_arg(a, sh) }}'); c.append(f'    for i in 0..4 {{ if r.on() {{ r.list({p}_out({p}_shr_par({ld(P+"_A[i]")}))) }} }}')
    if t=='u32':
        for d in('left','right'):
            o.append(f'fn {p}_rot_{d}(a: {T}, k: u32) -> {T} {{ {S}.rotate_{d}(a, k) }}'); c.append(f'    for k in [0u32, 1u32, 7u32, 16u32, 31u32, 32u32, 33u32, 4294967295u32] {{ if r.on() {{ r.list({p}_out({p}_rot_{d}({ld(P+"_A[1]")}, k))) }} }}')
    if t=='i16': 
        o.append(f'fn {p}_madd(a: {T}, b: {T}) -> simd<i32, {n//2}> {{ {S}.madd(a, b) }}'); c.append(f'    for i in 0..4 {{ if r.on() {{ r.list(sx_i32x{n//2}_out({p}_madd({ld(P+"_A[i]")}, {ld(P+"_B[i]")}))) }} }}')
        c.append(f'    if r.on() {{ r.list(sx_i32x{n//2}_out({p}_madd({S}.splat(-32768), {S}.splat(-32768)))) }}')
    if (t,n)==('i16',16): c.append(f'    for i in 0..4 {{ if r.on() {{ r.list({p}_out({S}.widen_u8(std.simd.u8x16.from_array(SX_U8X16_A[i])))) }} }}')
    if (t,n)==('i32',8): c.append(f'    for i in 0..4 {{ if r.on() {{ r.list({p}_out({S}.widen_i16(std.simd.i16x8.from_array(SX_I16X8_A[i])))) }} }}')
    if t=='u8':
        one('lower',f'{S}.to_ascii_lower(a)')
        o.append(f'fn {p}_range(a: {T}, lo: u8, hi: u8) -> u64 {{ {S}.in_range(a, lo, hi).bitmask(){"" if n==64 else ".to_u64()"} }}')
        for lo,hi in((65,90),(0,255),(128,254),(127,128),(9,9),(91,90)): c.append(f'    if r.on() {{ r.u({p}_range({ld(P+"_A[1]")}, {lo}, {hi})) }}')
        o.append(f'fn {p}_sel8(a: {T}, b: {T}) -> {T} {{ std.simd.boolx{n}.select_u8(a < b, 200, 7) }}'); c.append(f'    for i in 0..4 {{ if r.on() {{ r.list({p}_out({p}_sel8({ld(P+"_A[i]")}, {ld(P+"_B[i]")}))) }} }}')
        idx=[0,1,15,16,17,31,32,63,64,126,127,128,129,143,240,255]
        o.append(f'const {P}_T: [u8; {n}] = [{", ".join(str((i*7+3)%256) for i in range(n))}]')
        o.append(f'const {P}_I: [[u8; {n}]; 3] = [[{", ".join(str(idx[i%16]) for i in range(n))}], [{", ".join(str(15-i%16) for i in range(n))}], [{", ".join(str(idx[(i*5+3)%16]) for i in range(n))}]]')
        o.append(f'fn {p}_swz(a: {T}, b: {T}) -> {T} {{ {S}.swizzle(a, b) }}'); c.append(f'    for i in 0..3 {{ if r.on() {{ r.list({p}_out({p}_swz({ld(P+"_T")}, {ld(P+"_I[i]")}))) }} }}')
        o.append(f'fn {p}_nib(a: {T}) -> {T} {{ {S}.swizzle(a, a >> 4) & {S}.swizzle({ld(P+"_T")}, a & 15) }}'); c.append(f'    if r.on() {{ r.list({p}_out({p}_nib({ld(P+"_A[3]")}))) }}')
        for k in(0,1,2,3,8,15,16):
            o.append(f'fn {p}_al{k}(a: {T}, b: {T}) -> {T} {{ {S}.alignr(a, b, {k}u32) }}'); c.append(f'    if r.on() {{ r.list({p}_out({p}_al{k}({ld(P+"_T")}, {ld(P+"_A[1]")}))) }}')
        o.append(f'fn {p}_tail(b: [u8], at: u64, pad: u8) -> {T} {{ {S}.load_tail(b, at, pad) }}')
        for L in(5,n,n+3): c.append(f'    for at in [0u64, 1u64, 3u64, {L-1}u64, {L}u64, {L+1}u64, 18446744073709551615u64] {{ if r.on() {{ r.list({p}_out({p}_tail(sx_bytes({L}), at, 171))) }} }}')
    c.append(f'    if r.on() {{ r.list({p}_out({S}.splat({edges(t)[4]}))) }}')
    o.append(f'fn {p}_lane(a: {T}, i: u64) -> {t} {{ {S}.lane(a, i) }}'); c.append(f'    for i in [0u64, 1u64, {n-1}u64, {n}u64, 18446744073709551615u64] {{ if r.on() {{ r.{"u" if t[0]=="u" else "i"}({p}_lane({ld(P+"_A[1]")}, i).to_{t[0]}64()) }} }}')
    N=n*b
    o.append(f'fn {p}_load(x: [u8], at: u64) -> {T} {{ {S}.load(x, at) }}'); ats=lambda q:f'[0u64, 1u64, 3u64, {q}u64, 18446744073709551615u64]'
    c.append(f'    for at in {ats(4)} {{ if r.on() {{ r.list({p}_out({p}_load(sx_bytes({N+3}), at))) }} }}'); c.append(f'    if r.on() {{ r.list({p}_out({p}_load(sx_bytes({N-1}), 0))) }}')
    o+=[f'fn {p}_store(a: {T}, at: u64) -> Vec<u64> {{',f'    let d: [u8; {N+3}] = [9; {N+3}]',f'    {S}.store(a, mut d, at)','    let o: Vec<u64> = []','    for x in d { o.push(x.to_u64()) }','    o','}']
    c.append(f'    for at in {ats(4)} {{ if r.on() {{ r.list({p}_store({ld(P+"_A[1]")}, at)) }} }}')
    o+=[f'fn {p}_ls(x: [{t}], at: u64) -> {T} {{ {S}.load_slice(x, at) }}']
    o.append(f'const {P}_L: [{t}; {n+3}] = {arr(t,n+3,3,5)}')
    c.append(f'    for at in {ats(4)} {{ if r.on() {{ r.list({p}_out({p}_ls({P}_L, at))) }} }}')
    o+=[f'fn {p}_ss(a: {T}, at: u64) -> Vec<u64> {{',f'    let d: [{t}; {n+3}] = [9; {n+3}]',f'    {S}.store_slice(a, mut d, at)','    let o: Vec<u64> = []',f'    for x in d {{ o.push({"x.to_u64()" if t[0]=="u" else "x.to_i64().to_u64()"}) }}','    o','}']
    c.append(f'    for at in {ats(4)} {{ if r.on() {{ r.list({p}_ss({ld(P+"_A[1]")}, at)) }} }}')
    if n==16 and t=='u8': o+=['fn sx_bytes(n: u64) -> Vec<u8> {','    let o: Vec<u8> = []','    for i in 0..n { o.push(((i * 37 + 131) & 255).to_u8()) }','    o','}']
    open(f'{D}/simd_{X}.blood','w').write('\n'.join(o)+f'\n\npub fn case_simd_{X}(mut r: Rec) needs {{ std.sys.Stdio }} {{\n'+'\n'.join(c)+'\n}\n')
def bools():
    o=['namespace runcases','','// Written by mksimd.py.'];c=[]
    for n in(4,8,16,32,64):
        for q,v in(('n','false'),('y','true')): c.append(f'    if r.on() {{ r.u(std.simd.boolx{n}.splat({v}).bitmask(){"" if n==64 else ".to_u64()"}) }}')
        for k in range(3):
            a='['+', '.join(('true' if (i*(2*k+1)+k)%(k+2)==0 or i==n-1 else 'false') for i in range(n))+']'
            o+=[f'const SX_BOOL{n}_{k}: [bool; {n}] = {a}']
            c.append(f'    if r.on() {{ let m = std.simd.boolx{n}.from_array(SX_BOOL{n}_{k}); r.list([std.simd.boolx{n}.bitmask(m){"" if n==64 else ".to_u64()"}, if std.simd.boolx{n}.any(m) {{ 1 }} else {{ 0 }}, if std.simd.boolx{n}.all(m) {{ 1 }} else {{ 0 }}]) }}')
            for i in(0,n-1,n): c.append(f'    if r.on() {{ r.b(std.simd.boolx{n}.lane(std.simd.boolx{n}.from_array(SX_BOOL{n}_{k}), {i})) }}')
    open(D+'/simd_bool.blood','w').write('\n'.join(o)+'\n\npub fn case_simd_bool(mut r: Rec) needs { std.sys.Stdio } {\n'+'\n'.join(c)+'\n}\n')
def main():
    for t,n in SHAPES: shape(t,n)
    bools()
if __name__=='__main__': main()
