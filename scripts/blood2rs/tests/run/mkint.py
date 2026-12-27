"""Writes src/int_*.blood and src/conv_*.blood: every operator and conversion of every integer type."""
import os
D=os.path.join(os.path.dirname(os.path.abspath(__file__)),'src')
W={'u8':8,'u16':16,'u32':32,'u64':64,'i8':8,'i16':16,'i32':32,'i64':64}
def vals(t):
    n=W[t]
    if t[0]=='u': v=[0,1,3,(1<<(n-1))-1,1<<(n-1),(1<<n)-1]
    else: v=[-(1<<(n-1)),-7,-1,0,1,3,(1<<(n-1))-1]
    return v
OPS=[('add','+'),('sub','-'),('mul','*'),('div','/'),('rem','%'),('and','&'),('or','|'),('xor','^')]
CMP=[('lt','<'),('le','<='),('eq','=='),('ne','!='),('gt','>'),('ge','>=')]
def lit(v): return str(v)
def main():
    for t,n in W.items():
        o=['namespace runcases','']
        put='r.u' if t[0]=='u' else 'r.i'; wide='' if n==64 else '.to_u64()' if t[0]=='u' else '.to_i64()'
        V=f'V_{t.upper()}'; vs=vals(t); C=f'C_{t.upper()}'; cs=[0,1,n//2,n-1,n,n+1,255 if n==8 and t[0]=='u' else 100]
        S=f'S_{t.upper()}'; ss=[vs[0],vs[2],vs[-1]]; o+=[f'const {S}: [{t}; 3] = [{", ".join(map(lit,ss))}]',f'const {V}: [{t}; {len(vs)}] = [{", ".join(map(lit,vs))}]',f'const {C}: [{t}; {len(cs)}] = [{", ".join(map(str,cs))}]',f'struct Cell_{t} {{ x: {t}, y: {t} }}'.replace('Cell_',f'Cell'+t.upper()+' ').replace(f' {t} {{',' {',1),'']
        body=[]
        for kind,at in(('','') ,('_t','@overflow(trap)\n'),('_w','@overflow(wrap)\n')):
            for nm,op in OPS:
                f=f'{t}_{nm}{kind}'
                o.append(f'{at}fn {f}(a: {t}, b: {t}) -> {t} {{ a {op} b }}')
                o.append(f'{at}fn {f}_set(a: {t}, b: {t}) -> {t} {{ let x = a; x {op}= b; x }}')
                o.append(f'{at}fn {f}_at(a: {t}, b: {t}) -> {t} {{ let x: [{t}; 2] = [a, b]; x[0] {op}= x[1]; x[0] }}')
                o.append(f'{at}fn {f}_field(a: {t}, b: {t}) -> {t} {{ let c = Cell{t.upper()} {{ x: a, y: b }}; c.x {op}= c.y; c.x }}')
                for s in('',) if kind=='_t' else ('','_set','_at','_field'): v=V if s=='' and kind!='_t' else S; body.append((v,v,f'{put}({f}{s}(a, b){wide})'))
            for nm,op in(('shl','<<'),('shr','>>')):
                f=f'{t}_{nm}{kind}'
                o.append(f'{at}fn {f}(a: {t}, b: {t}) -> {t} {{ a {op} b }}')
                o.append(f'{at}fn {f}_set(a: {t}, b: {t}) -> {t} {{ let x = a; x {op}= b; x }}')
                for s in('',) if kind=='_t' else ('','_set'): body.append((V if s=='' and kind!='_t' else S,C,f'{put}({f}{s}(a, b){wide})'))
            o.append(f'{at}fn {t}_mix{kind}(a: {t}, b: {t}) -> {t} {{ (a + b) * 2 - a / 2 }}')
            body.append((V,V,f'{put}({t}_mix{kind}(a, b){wide})'))
            o.append(f'{at}fn {t}_not{kind}(a: {t}) -> {t} {{ ~a }}'); body.append((V,None,f'{put}({t}_not{kind}(a){wide})'))
            if t[0]=='i':
                o.append(f'{at}fn {t}_neg{kind}(a: {t}) -> {t} {{ -a }}'); body.append((V,None,f'{put}({t}_neg{kind}(a){wide})'))
        for nm,op in CMP:
            o.append(f'fn {t}_{nm}(a: {t}, b: {t}) -> bool {{ a {op} b }}'); body.append((V,V,f'r.b({t}_{nm}(a, b))'))
        o+=['',f'pub fn case_int_{t}(mut r: Rec) needs {{ std.sys.Stdio }} {{']
        for a,b,c in body:
            o.append(f'    for a in {a} {{ for b in {b} {{ if r.on() {{ {c} }} }} }}' if b else f'    for a in {a} {{ if r.on() {{ {c} }} }}')
        o.append('}'); open(f'{D}/int_{t}.blood','w').write('\n'.join(o)+'\n')
        # conversions
        o=['namespace runcases','',f'const W_{t.upper()}: [{t}; {len(vs)}] = [{", ".join(map(lit,vs))}]','',f'pub fn case_conv_{t}(mut r: Rec) needs {{ std.sys.Stdio }} {{',f'    for a in W_{t.upper()} {{']
        for q in W:
            if q!=t: o.append(f'        if r.on() {{ {"r.u" if q[0]=="u" else "r.i"}(a.to_{q}(){"" if q in("u64","i64") else ".to_u64()" if q[0]=="u" else ".to_i64()"}) }}')
        if t!='u8': o.append('        if r.on() { r.u((a.to_u8() ^ 0x80).to_u64()) }\n        if r.on() { r.i(a.to_i8().to_i16().to_i64() * 2) }' if t!='i8' else '        if r.on() { r.u((a.to_u8() ^ 0x80).to_u64()) }')
        o.append('        if r.on() { r.f(a.to_f64()) }')
        o+=['    }','}']; open(f'{D}/conv_{t}.blood','w').write('\n'.join(o)+'\n')
if __name__=='__main__': main()
