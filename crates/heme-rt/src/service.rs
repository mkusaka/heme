//! Services that a scope can replace: Blood's `service`, `layer` and `provide`.
//!
//! Every service has a system layer, which its functions call directly while nothing is provided;
//! that costs one test of a thread-local flag. [`Service::provide`] puts a layer in front of it
//! until the returned value is dropped, also when a panic unwinds. While a layer runs, the scope is
//! the one it was provided in, so a layer that calls its own service reaches what it wraps.
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::ops::Deref;
use std::sync::Arc;

/// Names a service whose layers implement the trait `T`.
pub struct Service<T: ?Sized>(PhantomData<fn(&T)>);

/// A layer without state: a `&'static T` for the trait `T` of the service.
type Fixed = &'static (dyn Any + Send + Sync);

/// How many layers without state a scope holds before it needs the heap.
const FIXED: usize = 4;

/// The layers in scope. The ones without state that were provided last are held in place, the last of them innermost:
/// Blood provides a layer without the heap, and programs do it for every read from a terminal.
#[derive(Clone)]
struct Scope {
    fixed: [Option<Fixed>; FIXED],
    rest: Option<Arc<Frame>>,
}

/// One provided layer and the scope around it.
struct Frame {
    /// An `Arc<T>` for the trait `T` of the service. `None` when the frame only holds what found no place in [`Scope`].
    layer: Option<Box<dyn Any + Send + Sync>>,
    outer: Scope,
}

impl Scope {
    const NONE: Scope = Scope {
        fixed: [None; FIXED],
        rest: None,
    };
    fn of(frame: Arc<Frame>) -> Scope {
        Scope {
            rest: Some(frame),
            ..Scope::NONE
        }
    }
    fn is_none(&self) -> bool {
        self.fixed[0].is_none() && self.rest.is_none()
    }
    /// The scope with only the first `n` of the layers held in place.
    fn first(&self, n: usize) -> Scope {
        let mut scope = self.clone();
        scope.fixed[n..].fill(None);
        scope
    }
}

thread_local! {
    static PROVIDED: Cell<bool> = const { Cell::new(false) };
    static SCOPE: RefCell<Scope> = const { RefCell::new(Scope::NONE) };
    /// The scope whose innermost layer a call has just been given to, for [`own`].
    static CALLED: RefCell<Option<Scope>> = const { RefCell::new(None) };
}

fn enter(scope: Scope) -> Provided {
    PROVIDED.set(!scope.is_none());
    Provided(SCOPE.replace(scope))
}

/// Puts the previous scope back when dropped.
#[must_use = "the layer goes away with this value"]
pub struct Provided(Scope);

impl Drop for Provided {
    fn drop(&mut self) {
        let old = std::mem::replace(&mut self.0, Scope::NONE);
        PROVIDED.set(!old.is_none());
        // The layer is dropped after the borrow has ended: it may call services.
        let gone = SCOPE.replace(old);
        drop(gone);
    }
}

enum Layer<T: ?Sized + 'static> {
    Shared(Arc<T>),
    Fixed(&'static T),
}

/// The layer a call runs. Dropping it ends the call.
pub struct Active<T: ?Sized + 'static> {
    layer: Layer<T>,
    _scope: Provided,
}

impl<T: ?Sized> Deref for Active<T> {
    type Target = T;
    fn deref(&self) -> &T {
        match &self.layer {
            Layer::Shared(layer) => layer,
            Layer::Fixed(layer) => layer,
        }
    }
}

impl<T: ?Sized + Send + Sync + 'static> Service<T> {
    #[allow(clippy::new_without_default, reason = "only used in statics")]
    pub const fn new() -> Self {
        Self(PhantomData)
    }

    /// Puts `layer` in front of what is in scope now.
    pub fn provide(&self, layer: Arc<T>) -> Provided {
        let outer = SCOPE.with_borrow(Clone::clone);
        enter(Scope::of(Arc::new(Frame {
            layer: Some(Box::new(layer)),
            outer,
        })))
    }

    /// [`Service::provide`] for a layer without state, which does not allocate.
    pub fn provide_fixed(&self, layer: &'static &'static T) -> Provided {
        let mut scope = SCOPE.with_borrow(Clone::clone);
        let at = scope.fixed.iter().position(Option::is_none);
        let at = at.unwrap_or_else(|| {
            let outer = std::mem::replace(&mut scope, Scope::NONE);
            scope = Scope::of(Arc::new(Frame { layer: None, outer }));
            0
        });
        scope.fixed[at] = Some(layer);
        enter(scope)
    }

    /// The innermost layer in scope, or `None` for the system's.
    #[inline]
    pub fn active(&self) -> Option<Active<T>> {
        if PROVIDED.get() { self.find() } else { None }
    }

    #[cold]
    fn find(&self) -> Option<Active<T>> {
        let mut scope = SCOPE.with_borrow(Clone::clone);
        loop {
            for i in (0..FIXED).rev() {
                let Some(layer) = scope.fixed[i].and_then(|l| l.downcast_ref::<&'static T>())
                else {
                    continue;
                };
                CALLED.replace(Some(scope.first(i + 1)));
                return Some(Active {
                    layer: Layer::Fixed(layer),
                    _scope: enter(scope.first(i)),
                });
            }
            let frame = scope.rest.take()?;
            let layer = frame.layer.as_ref();
            if let Some(layer) = layer.and_then(|l| l.downcast_ref::<Arc<T>>()) {
                CALLED.replace(Some(Scope::of(Arc::clone(&frame))));
                return Some(Active {
                    layer: Layer::Shared(Arc::clone(layer)),
                    _scope: enter(frame.outer.clone()),
                });
            }
            scope = frame.outer.clone();
        }
    }

    /// The layer of a service without a system layer. Blood refuses to compile a call where none
    /// is provided; here it stops the program.
    pub fn required(&self, name: &str) -> Active<T> {
        self.active()
            .unwrap_or_else(|| panic!("no layer provides {name}"))
    }
}

/// For a call that goes to the system's layer: no layer was given it.
#[inline]
pub fn no_layer() {
    CALLED.with_borrow_mut(|c| {
        if c.is_some() {
            *c = None;
        }
    });
}

/// At the start of what a service gives for a function that a layer leaves out. Such a body calls the functions of
/// the layer that was called, also through other functions, and not those of the layer around it.
#[inline]
pub fn own() -> Option<Provided> {
    CALLED.take().map(enter)
}

/// What a new task inherits: the layers in scope where it is started.
#[derive(Clone)]
pub struct Inherited(Scope);

pub fn inherit() -> Inherited {
    Inherited(SCOPE.with_borrow(Clone::clone))
}
impl Inherited {
    /// Brings the layers into scope on this thread until the value is dropped.
    pub fn enter(&self) -> Provided {
        enter(self.0.clone())
    }
}

/// Stops on a function that a layer neither defines nor passes on.
#[cold]
pub fn undefined(name: &str) -> ! {
    panic!("this layer does not define {name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    trait Say: Send + Sync {
        fn word(&self) -> crate::Str;
    }
    static SAY: Service<dyn Say> = Service::new();
    fn word() -> crate::Str {
        match SAY.active() {
            Some(layer) => layer.word(),
            None => crate::Str::from("system"),
        }
    }
    struct Fixed(&'static str);
    impl Say for Fixed {
        fn word(&self) -> crate::Str {
            crate::Str::from(self.0)
        }
    }
    struct Around;
    impl Say for Around {
        fn word(&self) -> crate::Str {
            crate::Str::from(format!("<{}>", word()))
        }
    }

    #[test]
    fn a_layer_reaches_what_it_wraps_and_goes_away_with_its_scope() {
        assert_eq!(word(), "system");
        {
            let _outer = SAY.provide(Arc::new(Around));
            assert_eq!(word(), "<system>");
            {
                let _a = SAY.provide(Arc::new(Fixed("a")));
                let _b = SAY.provide(Arc::new(Around));
                assert_eq!(word(), "<a>");
                assert_eq!(word(), "<a>");
            }
            assert_eq!(word(), "<system>");
        }
        assert_eq!(word(), "system");
    }

    /// More layers without state than a scope holds in place, between layers with state.
    #[test]
    fn layers_without_state_keep_their_order_and_do_not_allocate() {
        let _a = SAY.provide(Arc::new(Fixed("a")));
        let before = crate::heap_allocs();
        let _layer_1 = SAY.provide_fixed(&(&Around as &dyn Say));
        let _layer_2 = SAY.provide_fixed(&(&Around as &dyn Say));
        assert_eq!(crate::heap_allocs(), before);
        assert_eq!(word(), "<<a>>");
        let _layer_3 = SAY.provide_fixed(&(&Around as &dyn Say));
        let _layer_4 = SAY.provide_fixed(&(&Around as &dyn Say));
        {
            let _layer_5 = SAY.provide_fixed(&(&Around as &dyn Say));
            assert_eq!(word(), "<<<<<a>>>>>");
            let _b = SAY.provide(Arc::new(Fixed("b")));
            let _layer_6 = SAY.provide_fixed(&(&Around as &dyn Say));
            assert_eq!(word(), "<b>");
        }
        assert_eq!(word(), "<<<<a>>>>");
    }

    /// `main` leaves out the layers that are the default anyway.
    #[test]
    fn a_default_layer_makes_no_difference_when_another_covers_it_for_a_while() {
        struct Default;
        impl Say for Default {
            fn word(&self) -> crate::Str {
                crate::Str::from("system".to_string())
            }
        }
        let calls = || {
            let mut seen = vec![word()];
            {
                let _b = SAY.provide(Arc::new(Around));
                seen.push(word());
                {
                    let _c = SAY.provide(Arc::new(Fixed("c")));
                    seen.push(word());
                }
                seen.push(word());
            }
            seen.push(word());
            seen
        };
        let without = calls();
        let _d = SAY.provide(Arc::new(Default));
        assert_eq!(calls(), without);
        assert_eq!(without, ["system", "<system>", "c", "<system>", "system"]);
    }

    #[test]
    fn a_panic_puts_the_scope_back() {
        let got = std::panic::catch_unwind(|| {
            let _a = SAY.provide(Arc::new(Fixed("a")));
            assert_eq!(word(), "a");
            panic!("out");
        });
        assert!(got.is_err());
        assert_eq!(word(), "system");
    }

    #[test]
    fn a_task_inherits_the_layers_of_its_parent() {
        let _a = SAY.provide(Arc::new(Fixed("a")));
        let scope = inherit();
        let child = std::thread::spawn(move || {
            let before = word();
            let _in = scope.enter();
            (before, word())
        });
        let got = child.join().unwrap();
        assert_eq!(got, (crate::Str::from("system"), crate::Str::from("a")));
    }
}
