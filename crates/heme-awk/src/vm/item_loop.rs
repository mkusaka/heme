//! Runs loops over fields and array elements; see `opt::item_loop`.

use super::{MAX_FIELD, Value, View, Vm, put_num};
use crate::array::Key;
use crate::code::{ItemLoop, Items};
use crate::utf;

impl Vm<'_> {
    /// Does as many rounds of loop `id` as possible. Returns whether that was all of them;
    /// otherwise the ordinary code goes on from the current value of the variable.
    #[inline(never)]
    pub(super) fn item_loop(&mut self, id: u32) -> bool {
        let prog = self.prog;
        let l: &ItemLoop = &prog.items[id as usize];
        let whole = |x: Option<f64>| {
            let x = x?;
            (x.trunc() == x && (1.0..=1e15).contains(&x)).then_some(x as usize)
        };
        let first = whole(self.c.plain_num(l.var));
        let last = whole(self.c.plain_num(l.limit));
        let (Some(first), Some(last)) = (first, last) else {
            return false;
        };
        let last = last - l.below;
        if last < first {
            return false;
        }
        let done = match l.body {
            Items::CountFields(..) | Items::CountCase(..) | Items::SumFields(_) => {
                self.field_items(&l.body, first, last)
            }
            Items::CountElems(from, to, x) => self.elem_items(from, first, last, |vm, _, s| {
                add(vm, to, Key::Text(s), x);
            }),
            Items::SumLengths(from, to) => {
                let utf8 = self.opt.utf8;
                self.elem_items(from, first, last, |vm, i, s| {
                    add(vm, to, Key::Int(i as i64), utf::char_len(s, utf8) as f64);
                })
            }
        };
        put_num(self.c.slot(l.var), done as f64);
        done > last
    }

    /// Returns the first field number that is left.
    fn field_items(&mut self, body: &Items, first: usize, last: usize) -> usize {
        let c = &mut self.c;
        let n = c.rec.nf(c.rdr.data());
        // The ordinary code reports a field number that is too large.
        let last = last.min(n).min(MAX_FIELD);
        if c.rec.is_changed() {
            return first;
        }
        let text = |k: usize| match c.rec.view(k, c.rdr.data()) {
            View::Input(s) => s,
            _ => &[],
        };
        match *body {
            Items::CountFields(arr, x) => {
                for k in first..=last {
                    let v = self.arrs[arr].entry(Key::Text(text(k)));
                    let new = v.num() + x;
                    put_num(v, new);
                }
            }
            Items::CountCase(arr, x, upper) => {
                for k in first..=last {
                    utf::map_case(text(k), upper, self.opt.utf8, &mut self.scratch);
                    let v = self.arrs[arr].entry(Key::Text(&self.scratch));
                    let new = v.num() + x;
                    put_num(v, new);
                }
            }
            Items::SumFields(to) => {
                let mut sum = match c.plain_num(to) {
                    Some(x) => x,
                    None if matches!(c.view(to), View::Uninit) => 0.0,
                    None => return first,
                };
                for k in first..=last {
                    sum += crate::num::to_num(text(k));
                }
                if first <= last {
                    put_num(self.c.slot(to), sum);
                }
            }
            _ => unreachable!("not a loop over fields"),
        }
        first.max(last + 1)
    }

    /// Calls `f` for the texts among the elements. Returns the first index that is left.
    fn elem_items(
        &mut self,
        from: usize,
        first: usize,
        last: usize,
        f: impl Fn(&mut Self, usize, &[u8]),
    ) -> usize {
        for i in first..=last {
            // Sharing the string keeps it alive while the other array changes.
            let s = match self.arrs[from].get(Key::Int(i as i64)) {
                Some(Value::Str(s) | Value::Input(s)) => s.clone(),
                _ => return i,
            };
            f(self, i, s.as_bytes());
        }
        last + 1
    }
}

fn add(vm: &mut Vm, arr: usize, key: Key, x: f64) {
    let v = vm.arrs[arr].entry(key);
    let new = v.num() + x;
    put_num(v, new);
}
