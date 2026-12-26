//! Runs loops that only compute with numbers; see `opt::num_loop`.

use super::{Res, Value, Vm, arith, put_num, rel, zero_division};
use crate::ast::{ArithOp, RelOp};
use crate::code::{LOOP_REGS, NumLoop, NumOp, Tag};

const MASK: usize = LOOP_REGS - 1;
/// Integers up to this size are exact as numbers.
const EXACT: i64 = 1 << 53;
/// A loop whose variables were not numbers this many times in a row is not tried again.
const GIVE_UP: u8 = 64;

/// The integer that a number is, except for -0, which integers cannot represent.
pub(super) fn exact(x: f64) -> Option<i64> {
    let i = x as i64;
    (i as f64 == x && i.unsigned_abs() <= EXACT as u64 && (i != 0 || x.is_sign_positive()))
        .then_some(i)
}

#[inline(always)]
fn within(x: i64, limit: i64) -> bool {
    x.wrapping_add(limit) as u64 <= 2 * limit as u64
}

/// Runs with integers. Returns the number of the exit, or the position of an instruction
/// whose result needs `f64`.
#[inline(never)]
fn run_integers(code: &[NumOp], r: &mut [i64; LOOP_REGS]) -> Result<u16, usize> {
    let mut pc = 0;
    macro_rules! reg {
        ($i:expr) => {
            r[$i as usize & MASK]
        };
    }
    macro_rules! jump {
        ($yes:expr, $t:expr) => {
            if $yes {
                pc = $t as usize;
            }
        };
    }
    loop {
        let here = pc;
        pc += 1;
        match code[here] {
            NumOp::Add { d, a, b } => {
                let x = reg!(a) + reg!(b);
                if !within(x, EXACT) {
                    return Err(here);
                }
                reg!(d) = x;
            }
            NumOp::Sub { d, a, b } => {
                let x = reg!(a) - reg!(b);
                if !within(x, EXACT) {
                    return Err(here);
                }
                reg!(d) = x;
            }
            NumOp::Neg { d, a } => {
                if reg!(a) == 0 {
                    return Err(here);
                }
                reg!(d) = -reg!(a);
            }
            NumOp::Mov { d, a } => reg!(d) = reg!(a),
            NumOp::Not { d, a } => reg!(d) = i64::from(reg!(a) == 0),
            NumOp::Cmp { op, d, a, b } => reg!(d) = i64::from(rel(op, &reg!(a), &reg!(b))),
            NumOp::Jmp { t } => pc = t as usize,
            NumOp::JTrue { want, a, t } => jump!((reg!(a) != 0) == want, t),
            NumOp::JLt { a, b, t } => jump!(reg!(a) < reg!(b), t),
            NumOp::JNotLt { a, b, t } => jump!(!rel(RelOp::Lt, &reg!(a), &reg!(b)), t),
            NumOp::JLe { a, b, t } => jump!(reg!(a) <= reg!(b), t),
            NumOp::JNotLe { a, b, t } => jump!(!rel(RelOp::Le, &reg!(a), &reg!(b)), t),
            NumOp::JEq { a, b, t } => jump!(reg!(a) == reg!(b), t),
            NumOp::JNe { a, b, t } => jump!(reg!(a) != reg!(b), t),
            NumOp::Mul { .. } | NumOp::Div { .. } | NumOp::Mod { .. } => return Err(here),
            NumOp::Exit { i } => return Ok(i),
        }
    }
}

/// Runs with `f64` from position `pc`. Returns the number of the exit.
#[inline(never)]
fn run_floats(code: &[NumOp], r: &mut [f64; LOOP_REGS], mut pc: usize) -> Res<u16> {
    macro_rules! reg {
        ($i:expr) => {
            r[$i as usize & MASK]
        };
    }
    macro_rules! jump {
        ($yes:expr, $t:expr) => {
            if $yes {
                pc = $t as usize;
            }
        };
    }
    loop {
        let op = code[pc];
        pc += 1;
        match op {
            NumOp::Add { d, a, b } => reg!(d) = reg!(a) + reg!(b),
            NumOp::Sub { d, a, b } => reg!(d) = reg!(a) - reg!(b),
            NumOp::Mul { d, a, b } => reg!(d) = reg!(a) * reg!(b),
            NumOp::Div { d, a, b } => {
                if reg!(b) == 0.0 {
                    return Err(zero_division(ArithOp::Div));
                }
                reg!(d) = reg!(a) / reg!(b);
            }
            NumOp::Mod { d, a, b } => reg!(d) = arith(ArithOp::Mod, reg!(a), reg!(b))?,
            NumOp::Neg { d, a } => reg!(d) = -reg!(a),
            NumOp::Mov { d, a } => reg!(d) = reg!(a),
            NumOp::Not { d, a } => reg!(d) = f64::from(u8::from(reg!(a) == 0.0)),
            NumOp::Cmp { op, d, a, b } => {
                reg!(d) = f64::from(u8::from(rel(op, &reg!(a), &reg!(b))));
            }
            NumOp::Jmp { t } => pc = t as usize,
            NumOp::JTrue { want, a, t } => jump!((reg!(a) != 0.0) == want, t),
            NumOp::JLt { a, b, t } => jump!(reg!(a) < reg!(b), t),
            NumOp::JNotLt { a, b, t } => jump!(!rel(RelOp::Lt, &reg!(a), &reg!(b)), t),
            NumOp::JLe { a, b, t } => jump!(reg!(a) <= reg!(b), t),
            NumOp::JNotLe { a, b, t } => jump!(!rel(RelOp::Le, &reg!(a), &reg!(b)), t),
            NumOp::JEq { a, b, t } => jump!(reg!(a) == reg!(b), t),
            NumOp::JNe { a, b, t } => jump!(reg!(a) != reg!(b), t),
            NumOp::Exit { i } => return Ok(i),
        }
    }
}

impl Vm<'_> {
    /// Runs loop `id` to its end and returns where to go on, or `None` if a variable does
    /// not hold a number yet.
    #[inline(never)]
    pub(super) fn num_loop(&mut self, id: u32) -> Res<Option<usize>> {
        let prog = self.prog;
        let l: &NumLoop = &prog.loops[id as usize];
        let failures = &mut self.loop_failures[id as usize];
        if *failures >= GIVE_UP {
            return Ok(None);
        }
        let mut f = [0.0; LOOP_REGS];
        for (r, o) in &l.loads {
            f[*r as usize & MASK] = match o.tag() {
                Tag::F => self.c.f[self.c.fb + o.index()],
                _ => match self.c.slot(*o) {
                    Value::Num(x) => *x,
                    Value::Uninit if l.strict & 1 << r == 0 => 0.0,
                    _ => {
                        *failures += 1;
                        return Ok(None);
                    }
                },
            };
        }
        *failures = 0;
        for (r, x) in &l.consts {
            f[*r as usize & MASK] = *x;
        }
        let mut from = 0;
        let mut exit = None;
        if l.integers {
            let mut i = [0; LOOP_REGS];
            let whole = f.iter().zip(&mut i).all(|(x, i)| {
                let v = exact(*x);
                *i = v.unwrap_or(0);
                v.is_some()
            });
            if whole {
                match run_integers(&l.code, &mut i) {
                    Ok(e) => exit = Some(e),
                    Err(pc) => from = pc,
                }
                f = i.map(|i| i as f64);
            }
        }
        let exit = match exit {
            Some(e) => e,
            None => run_floats(&l.code, &mut f, from)?,
        };
        for (r, o) in &l.stores {
            let x = f[*r as usize & MASK];
            match o.tag() {
                Tag::F => self.c.f[self.c.fb + o.index()] = x,
                _ => put_num(self.c.slot(*o), x),
            }
        }
        Ok(Some(l.exits[usize::from(exit)] as usize))
    }
}

// `num` decides which constants a plan may treat as integers; both must agree.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::num;

    #[test]
    fn exact_integers() {
        for x in [0.0, 1.0, -7.0, 9_007_199_254_740_992.0] {
            assert_eq!(exact(x), Some(x as i64));
            assert_eq!(num::as_int(x), Some(x as i64));
        }
        for x in [-0.0, 0.5, f64::NAN, f64::INFINITY, 9_007_199_254_740_994.0] {
            assert_eq!(exact(x), None);
        }
    }
}
