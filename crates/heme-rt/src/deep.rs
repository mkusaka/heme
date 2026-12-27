//! Values that contain values of their own type. Blood frees them without recursion, so a very deep one
//! does not need stack. The glue of Rust recurses, so such types have a `Drop` that hands their
//! children to `free` before the glue finds them.
use crate::{Map, Set, Str};
use std::cell::Cell;

/// A type that reaches itself through lists or boxes.
pub trait Deep: Sized {
    /// Whether there is a child that would be freed with this value.
    fn has_children(&self) -> bool;
    /// Takes the children out: they go to `todo`, or away at once without one.
    fn unnest(&mut self, todo: &mut Option<Vec<Self>>);
}

/// Shallow values are freed by plain recursion, which needs no list of its own.
const PLAIN: u32 = 64;
thread_local! {
    static LEVEL: Cell<u32> = const { Cell::new(0) };
}

/// Frees what is in `v`, for its `Drop`.
pub fn free<T: Deep>(v: &mut T) {
    let level = LEVEL.get();
    if level < PLAIN {
        LEVEL.set(level + 1);
        v.unnest(&mut None);
        LEVEL.set(level);
        return;
    }
    let mut todo = Some(vec![]);
    v.unnest(&mut todo);
    while let Some(mut one) = todo.as_mut().and_then(Vec::pop) {
        one.unnest(&mut todo);
    }
}

/// A list of children.
pub fn free_list<T: Deep>(v: &mut Vec<T>, todo: &mut Option<Vec<T>>) {
    match todo {
        Some(todo) => todo.append(v),
        None => v.clear(),
    }
}
/// A child in a box or a field.
pub fn free_one<T: Deep + Hollow>(v: &mut T, todo: &mut Option<Vec<T>>) {
    let v = take(v);
    match todo {
        Some(todo) => todo.push(v),
        None => drop(v),
    }
}

/// A value and the copy of it that still lacks the children.
pub type Pair<'a, T> = (&'a T, &'a mut T);

/// `.clone()` of a type that reaches itself, which does not need stack for the depth either.
pub trait DeepCopy: Deep {
    /// A copy without the children.
    fn bare(&self) -> Self;
    /// Copies the children to `to`, a `bare` copy. Theirs are left to `todo`, or copied at once without one.
    fn copy_children<'a>(&'a self, to: &'a mut Self, todo: &mut Option<Vec<Pair<'a, Self>>>);
}
#[inline]
pub fn copy<T: DeepCopy>(v: &T) -> T {
    let mut to = v.bare();
    if v.has_children() {
        copy_rest(v, &mut to);
    }
    to
}
fn copy_rest<T: DeepCopy>(v: &T, to: &mut T) {
    let level = LEVEL.get();
    if level < PLAIN {
        LEVEL.set(level + 1);
        v.copy_children(to, &mut None);
        LEVEL.set(level);
        return;
    }
    let mut todo = Some(vec![(v, to)]);
    while let Some((v, to)) = todo.as_mut().and_then(Vec::pop) {
        v.copy_children(to, &mut todo);
    }
}
/// A list of children.
pub fn copy_list<'a, T: DeepCopy + Clone>(
    v: &'a [T],
    to: &'a mut Vec<T>,
    todo: &mut Option<Vec<Pair<'a, T>>>,
) {
    let Some(todo) = todo else {
        *to = crate::clone_vec(v);
        return;
    };
    to.reserve_exact(v.len());
    to.extend(v.iter().map(T::bare));
    todo.extend(v.iter().zip(to).filter(|(v, _)| v.has_children()));
}
/// A child in a box or a field, for which `to` has a `bare` copy.
pub fn copy_one<'a, T: DeepCopy>(v: &'a T, to: &'a mut T, todo: &mut Option<Vec<Pair<'a, T>>>) {
    match todo {
        Some(todo) => todo.push((v, to)),
        None if v.has_children() => copy_rest(v, to),
        None => {}
    }
}

/// A value that owns nothing, to leave behind where another one is taken out. A type with a `Drop`
/// cannot be taken apart otherwise.
pub trait Hollow {
    fn hollow() -> Self;
}
#[inline]
pub fn take<T: Hollow>(v: &mut T) -> T {
    std::mem::replace(v, T::hollow())
}
macro_rules! hollow {
    ($($t:ty)*) => {$(
        impl Hollow for $t {
            #[inline]
            fn hollow() -> Self {
                <$t>::default()
            }
        }
    )*};
}
hollow! { u8 u16 u32 u64 i8 i16 i32 i64 f32 f64 bool Str }
impl<T> Hollow for Vec<T> {
    #[inline]
    fn hollow() -> Self {
        Vec::new()
    }
}
impl<T> Hollow for Option<T> {
    #[inline]
    fn hollow() -> Self {
        None
    }
}
impl<T: Hollow> Hollow for Box<T> {
    fn hollow() -> Self {
        Box::new(T::hollow())
    }
}
impl<A: Hollow, B: Hollow> Hollow for (A, B) {
    #[inline]
    fn hollow() -> Self {
        (A::hollow(), B::hollow())
    }
}
impl<K, V> Hollow for Map<K, V> {
    fn hollow() -> Self {
        Map::new()
    }
}
impl<K> Hollow for Set<K> {
    fn hollow() -> Self {
        Set::new()
    }
}
impl Hollow for crate::Number {
    #[inline]
    fn hollow() -> Self {
        crate::Number { text: Str::new() }
    }
}
