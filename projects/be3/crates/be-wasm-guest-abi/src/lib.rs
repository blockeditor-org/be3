#[cfg(target_arch = "wasm32")]
pub mod wasm;

use std::sync::Arc;

/// The guest's side of the boundary, `be3:guest` (wit/guest.wit), which every host answers.
#[doc(hidden)]
pub mod bindings {
    be_wasm_canonical_bindgen::guest!(path: "wit", world: "guest");
}

#[derive(Clone)]
pub struct Waker(Arc<dyn Fn() + Send + Sync>);

impl Waker {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(wake))
    }

    pub fn wake(&self) {
        (self.0)();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Running,
    Finished,
}

pub trait Guest: Sized + 'static {
    fn start(waker: Waker, outbound: &mut Vec<Vec<u8>>) -> Result<Self, String>;

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        woken: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String>;
}

#[macro_export]
macro_rules! guest {
    ($guest:ty) => {
        $crate::guest!($guest, || {});
    };
    ($guest:ty, $before:expr) => {
        #[cfg(target_arch = "wasm32")]
        const _: () = {
            ::std::thread_local! {
                static GUEST: ::core::cell::RefCell<::core::option::Option<$guest>> =
                    const { ::core::cell::RefCell::new(::core::option::Option::None) };
            }

            struct Exports;

            impl $crate::bindings::exports::be3::guest::program::Guest for Exports {
                fn start() {
                    ($before)();
                    $crate::wasm::start(&GUEST);
                }

                fn step() {
                    $crate::wasm::step(&GUEST);
                }

                fn shutdown() {
                    $crate::wasm::shutdown(&GUEST);
                }
            }

    $crate::bindings::export!(Exports with_types_in $crate::bindings);
        };
    };
}
