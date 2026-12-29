use be_lib_stable_hash::HashMap;
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};

use be_sdk_api::EditorInstanceId;

use crate::editor_session::Views;
use crate::host::Host;
use crate::{Frame, ViewHandler, Waker};

#[derive(Default)]
pub(crate) struct ModuleState {
    handler: RefCell<Option<Box<dyn ViewHandler>>>,
    locals: RefCell<HashMap<TypeId, Rc<dyn Any>>>,
    wakers: Arc<Mutex<HashMap<EditorInstanceId, Waker>>>,
    framing: Cell<bool>,
}

#[derive(Clone, Default)]
pub struct Module(Rc<ModuleState>);

impl Module {
    pub(crate) fn from_state(state: Rc<ModuleState>) -> Self {
        Self(state)
    }

    pub(crate) fn downgrade(&self) -> Weak<ModuleState> {
        Rc::downgrade(&self.0)
    }

    /// Has `views` make what draws the app's views, unless something does.
    pub(crate) fn draw_with(&self, views: &Views) {
        if self.0.handler.borrow().is_none() {
            let handler = views(self);
            *self.0.handler.borrow_mut() = Some(handler);
        }
    }

    pub fn with_handler<R>(&self, act: impl FnOnce(&mut dyn ViewHandler) -> R) -> Option<R> {
        let mut handler = self.0.handler.borrow_mut();
        Some(act(handler.as_deref_mut()?))
    }

    /// Has the app draw the frames `draw` asks its handler for.
    pub(crate) fn frame(
        &self,
        draw: impl FnOnce(&mut dyn ViewHandler) -> Vec<Frame>,
    ) -> Vec<Frame> {
        self.0.framing.set(true);
        let frames = self.with_handler(draw);
        self.0.framing.set(false);
        frames.unwrap_or_default()
    }

    /// Whether the app is drawing its frame (`frame`).
    pub(crate) fn framing(&self) -> bool {
        self.0.framing.get()
    }

    pub fn waker(&self) -> Waker {
        let wakers = Arc::clone(&self.0.wakers);
        let waker = Waker::default();
        waker.install(move || {
            let held: Vec<Waker> = wakers
                .lock()
                .unwrap_or_else(|held| held.into_inner())
                .values()
                .cloned()
                .collect();
            for waker in held {
                waker.wake();
            }
        });
        waker
    }

    pub(crate) fn enter(&self, instance: EditorInstanceId, host: &Host) {
        host.join_module(self);
        self.wakers().insert(instance, host.waker.clone());
    }

    pub(crate) fn leave(&self, instance: EditorInstanceId) {
        self.wakers().remove(&instance);
    }

    fn wakers(&self) -> std::sync::MutexGuard<'_, HashMap<EditorInstanceId, Waker>> {
        self.0
            .wakers
            .lock()
            .unwrap_or_else(|held| held.into_inner())
    }

    pub fn local<T: 'static>(&self, make: impl FnOnce() -> T) -> Rc<T> {
        let mut locals = self.0.locals.borrow_mut();
        let held = locals
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Rc::new(make()) as Rc<dyn Any>);
        Rc::clone(held)
            .downcast()
            .expect("a module local is keyed by its own type")
    }
}
