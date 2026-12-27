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

type Scope = Option<Arc<Frame>>;

/// One provided layer and the scope around it.
struct Frame {
    /// An `Arc<T>` for the trait `T` of the service.
    layer: Box<dyn Any + Send + Sync>,
    outer: Scope,
}

thread_local! {
    static PROVIDED: Cell<bool> = const { Cell::new(false) };
    static SCOPE: RefCell<Scope> = const { RefCell::new(None) };
    /// The layer that a call has just been given to, for [`own`].
    static CALLED: RefCell<Scope> = const { RefCell::new(None) };
}

fn enter(scope: Scope) -> Provided {
    PROVIDED.set(scope.is_some());
    Provided(SCOPE.replace(scope))
}

/// Puts the previous scope back when dropped.
#[must_use = "the layer goes away with this value"]
pub struct Provided(Scope);

impl Drop for Provided {
    fn drop(&mut self) {
        let old = self.0.take();
        PROVIDED.set(old.is_some());
        SCOPE.replace(old);
    }
}

/// The layer a call runs. Dropping it ends the call.
pub struct Active<T: ?Sized> {
    layer: Arc<T>,
    _scope: Provided,
}

impl<T: ?Sized> Deref for Active<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.layer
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
        enter(Some(Arc::new(Frame {
            layer: Box::new(layer),
            outer,
        })))
    }

    /// The innermost layer in scope, or `None` for the system's.
    #[inline]
    pub fn active(&self) -> Option<Active<T>> {
        if PROVIDED.get() { self.find() } else { None }
    }

    #[cold]
    fn find(&self) -> Option<Active<T>> {
        let mut at = SCOPE.with_borrow(Clone::clone);
        while let Some(frame) = at {
            if let Some(layer) = frame.layer.downcast_ref::<Arc<T>>() {
                CALLED.replace(Some(Arc::clone(&frame)));
                return Some(Active {
                    layer: Arc::clone(layer),
                    _scope: enter(frame.outer.clone()),
                });
            }
            at = frame.outer.clone();
        }
        None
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
    CALLED.take().map(|frame| enter(Some(frame)))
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
}
