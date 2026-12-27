"""floats.py DIR..: calls of Rust's floating point functions in translated code.

IEEE 754 fixes every bit of what `EXACT` lists, so Rust and Blood cannot differ in them. All others end in the C library of the system, or leave the sign of a
zero open. Blood computes them itself (std/math), and heme-math does the same. Any of them fails. `clippy.toml` of the repository forbids the same functions by
their types, which this search for names cannot do for `min` and `max`."""
import os,re,sys
EXACT={'sqrt':'rounded correctly by IEEE 754','mul_add':'one rounding, by IEEE 754','floor':'exact','ceil':'exact','trunc':'exact','round':'exact, halves away from zero as in Blood',
 'round_ties_even':'exact','fract':'one exact subtraction','abs':'one bit','copysign':'one bit','signum':'one bit','rem_euclid':'a remainder, which is exact, and at most one addition','div_euclid':'the same','clamp':'comparisons'}
OPEN='powf powi exp exp2 exp_m1 ln ln_1p log log2 log10 sin cos sin_cos tan asin acos atan atan2 sinh cosh tanh asinh acosh atanh cbrt hypot gamma ln_gamma erf erfc'.split()
CALL=re.compile(r'(?:\.|\bf(?:32|64)::)('+'|'.join([*OPEN,*EXACT])+r')\(|\b(f(?:32|64)::(?:min|max))\b|\blibc::('+'|'.join(OPEN+['pow'])+r')f?\(')
def calls(d):
    for a,_,fs in os.walk(d):
        for f in sorted(fs):
            if not f.endswith('.rs'): continue
            for n,l in enumerate(open(os.path.join(a,f)),1):
                c=re.sub(r'"(?:[^"\\]|\\.)*"','""',l).split('//')[0]
                for m in CALL.finditer(c): yield os.path.join(a,f),n,m[1] or m[2] or m[3],l.strip()
def wrong(d): return [f'{f}:{n}: `{w}` is not the same on every system: {l[:120]}' for f,n,w,l in calls(d) if w not in EXACT]
if __name__=='__main__':
    bad=[x for d in sys.argv[1:] for x in wrong(d)];n=sum(1 for d in sys.argv[1:] for _ in calls(d))
    print('\n'.join(bad+[f'{n} calls of floating point functions, {len(bad)} of them not fixed by IEEE 754']));sys.exit(1 if bad else 0)
