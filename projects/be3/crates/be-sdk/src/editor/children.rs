use std::cell::{Cell, RefCell};
use std::num::NonZeroU64;
use std::rc::Rc;

use be_sdk_api::{
    BlockPick, ChildId, ChildMode, ChildPreview, CreationProgress, DialogAnswer,
    EditorCapabilities, EditorState, InteractionMode, Picture, ResizeMode, ViewState,
};

use crate::SubregionContent;
use crate::host::{Host, Identity};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChildState {
    pub placed: bool,
    pub available: bool,
    pub active: bool,
    /// The serial of the `ChildMode::Active` it is placed in, once the host took that back.
    pub taken_back: Option<NonZeroU64>,
    /// What its editor says of itself.
    pub said: EditorState,
    /// Whether it is a picker showing a card the size it wants, which its placer frames.
    pub card: bool,
    pub interaction: Option<InteractionMode>,
    pub capabilities: EditorCapabilities,
    pub resize: ResizeMode,
    pub error: Option<String>,
    /// Whether `Toolkit::reopen_child` opens it again, after `error`.
    pub reopens: bool,
    pub child: Option<ChildId>,
    /// The view whose chrome is drawn in its placer's frame: its menu, and the actions it names.
    pub frame: ViewState,
    pub creation: Option<CreationProgress>,
    pub preview: ChildPreview,
    /// How a child shown as a dialog asked to be closed, once it did.
    pub answer: Option<DialogAnswer>,
    pub picked: Option<BlockPick>,
    pub title: Option<String>,
    pub icon: Option<Picture>,
    pub group: Option<String>,
    pub raised: u64,
    pub rung: u64,
    pub unresponsive: bool,
    pub notice: Option<String>,
}

impl ChildState {
    /// What is known of a child before the host tells of it: whether there is one.
    fn unknown(placed: bool) -> Self {
        Self {
            placed,
            ..Self::default()
        }
    }

    pub fn of(host: &Host, child: Option<ChildId>) -> Self {
        let Some(status) = child.and_then(|child| host.child_status(child)) else {
            return Self {
                child,
                ..Self::unknown(child.is_some())
            };
        };
        Self {
            placed: true,
            available: status.available,
            active: status.active,
            taken_back: status.taken_back,
            card: status.card,
            said: status.state,
            interaction: Some(status.interaction),
            capabilities: status.capabilities,
            resize: status.resize,
            error: status.error,
            reopens: status.reopens,
            child,
            frame: status.frame,
            creation: status.creation,
            preview: status.preview,
            answer: status.answer,
            picked: status.picked,
            title: status.title,
            icon: status.icon,
            group: status.group,
            raised: status.raised,
            rung: status.rung,
            unresponsive: status.unresponsive,
            notice: status.notice,
        }
    }
}

/// Which of the children an editor places the person entered, by the editor's own `key` for each:
/// it gets the input and the editor's frame (`ChildMode::Active`) until it is left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entered<K> {
    child: Option<K>,
    /// How many were entered: what the host takes back is told by it from what is entered anew.
    serial: u64,
}

impl<K> Default for Entered<K> {
    fn default() -> Self {
        Self {
            child: None,
            serial: 0,
        }
    }
}

impl<K: Copy + PartialEq> Entered<K> {
    pub fn child(&self) -> Option<K> {
        self.child
    }

    /// With the child `key` entered, anew if it was already: the host may have taken it back
    /// unheard.
    pub fn enter(self, key: K) -> Self {
        Self {
            child: Some(key),
            serial: self.serial + 1,
        }
    }

    pub fn leave(self) -> Self {
        Self {
            child: None,
            ..self
        }
    }

    /// How the child `key` is placed, if it is the one entered.
    pub fn mode(&self, key: K) -> Option<ChildMode> {
        let entered = self.child == Some(key);
        let serial = NonZeroU64::new(self.serial).filter(|_| entered)?;
        Some(ChildMode::Active(serial))
    }

    /// Whether the child `key`, now as `state` says, is out of what it was entered with: the host
    /// took that back, or it is placed no more, as in a row out of view.
    pub fn left(&self, key: K, state: &ChildState) -> bool {
        let taken_back = state.taken_back.map_or(0, NonZeroU64::get);
        self.child == Some(key) && (!state.placed || taken_back >= self.serial)
    }
}

struct Slot {
    shows: RefCell<Option<Identity>>,
    child: Cell<Option<ChildId>>,
    state: RefCell<ChildState>,
    on_state: Box<dyn Fn(&ChildState)>,
    on_details: Box<dyn Fn()>,
    on_focus: Box<dyn Fn()>,
}

type Slots = RefCell<Vec<(u64, Rc<Slot>)>>;

#[derive(Default)]
pub(super) struct Children {
    slots: Rc<Slots>,
    next: Cell<u64>,
    moved: Rc<Cell<bool>>,
}

impl Children {
    pub(super) fn add(
        &self,
        on_state: impl Fn(&ChildState) + 'static,
        on_details: impl Fn() + 'static,
        on_focus: impl Fn() + 'static,
    ) -> PlacedChild {
        let key = self.next.get();
        self.next.set(key + 1);
        let slot = Rc::new(Slot {
            shows: RefCell::default(),
            child: Cell::new(None),
            state: RefCell::default(),
            on_state: Box::new(on_state),
            on_details: Box::new(on_details),
            on_focus: Box::new(on_focus),
        });
        self.slots.borrow_mut().push((key, Rc::clone(&slot)));
        PlacedChild {
            key,
            slot,
            slots: Rc::downgrade(&self.slots),
            moved: Rc::clone(&self.moved),
        }
    }

    pub(super) fn take_moved(&self) -> bool {
        self.moved.take()
    }

    pub(super) fn follow(&self, host: &Host) {
        let slots: Vec<Rc<Slot>> = self
            .slots
            .borrow()
            .iter()
            .map(|(_, slot)| Rc::clone(slot))
            .collect();
        for slot in slots {
            if let Some(child) = slot.child.get() {
                if host.take_child_details(child) {
                    (slot.on_details)();
                }
                if host.take_child_focus(child) {
                    (slot.on_focus)();
                }
            }
            let state = ChildState::of(host, slot.child.get());
            if *slot.state.borrow() == state {
                continue;
            }
            slot.tell(state);
        }
    }
}

impl Slot {
    fn tell(&self, state: ChildState) {
        *self.state.borrow_mut() = state.clone();
        (self.on_state)(&state);
    }
}

pub struct PlacedChild {
    key: u64,
    slot: Rc<Slot>,
    slots: std::rc::Weak<Slots>,
    moved: Rc<Cell<bool>>,
}

impl PlacedChild {
    pub fn child(&self) -> Option<ChildId> {
        self.slot.child.get()
    }

    pub fn state(&self) -> ChildState {
        self.slot.state.borrow().clone()
    }

    /// Says what is to be placed here. Another than before starts as one nothing is known of yet, at
    /// once and not when the host next tells: nothing of the last is shown in its place.
    pub fn show(&self, content: Option<&SubregionContent>) {
        let shows = content.map(|content| Identity::of(&content.wire()));
        if self.slot.shows.replace(shows.clone()) == shows {
            return;
        }
        self.slot.child.set(None);
        let unknown = ChildState::unknown(content.is_some());
        if *self.slot.state.borrow() != unknown {
            self.slot.tell(unknown);
        }
    }

    /// Whether it needs another frame to tell: it said that a child is placed, and none is, as in a
    /// row out of view.
    pub fn place(&self, child: Option<ChildId>) -> bool {
        let state = self.slot.state.borrow();
        let untrue = child.is_none() && state.placed && state.child.is_none();
        if self.slot.child.replace(child) != child || untrue {
            self.moved.set(true);
        }
        untrue
    }
}

impl Drop for PlacedChild {
    fn drop(&mut self) {
        if let Some(slots) = self.slots.upgrade() {
            slots.borrow_mut().retain(|(key, _)| *key != self.key);
        }
    }
}
