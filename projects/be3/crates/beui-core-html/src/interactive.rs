use std::cell::{Cell, RefCell};
use std::rc::Rc;

use beui_tree::reactive::Callback;
use beui_types::input::{ImeEvent, KeyPress, PointerInput, PointerPress, WheelInput};
use beui_types::region::{Area, Claim};
use beui_types::{FingerMoves, Pos2, SoftKeyboard, Vec2};

use crate::node::NodeId;

pub use beui_types::forward::ForwardedInput;

#[derive(Default)]
pub struct Handlers {
    pub on_focus_change: Callback<bool>,
    pub on_activate: Callback<()>,
    pub on_key: Callback<KeyPress, bool>,
    pub on_text: Callback<String>,
    pub on_ime: Callback<ImeEvent>,
    pub on_hover_change: Callback<bool>,
    pub on_hover_move: Callback<PointerPress>,
    pub on_pointed_change: Callback<bool>,
    pub on_pointer: Callback<PointerInput, bool>,
    pub on_forward: Callback<ForwardedInput>,
    pub on_wheel: Callback<WheelInput, bool>,
    pub on_activate_change: Callback<bool>,
    pub on_step: Callback<f32>,
    pub on_motion: Callback<Vec2>,
    pub on_press_outside: Callback<Pos2>,
}

#[derive(Default)]
pub struct Switches {
    pub press_focus: Cell<bool>,
    pub ime: Cell<bool>,
    /// Whether it is a text with a caret (`KeyTarget::caret`).
    pub caret: Cell<bool>,
    pub hit_area: RefCell<Area>,
    pub capture_presses: RefCell<Area>,
    /// Whether it leaves a primary or middle press on a control inside it to that control.
    pub leaves_controls: Cell<bool>,
    /// Whether it is such a control: it takes the focus, and does not leave its own presses.
    pub control: Cell<bool>,
    /// Which presses it takes (projects/be3/decisions/beui_presses_are_declared_and_press_recognises_them.md),
    /// set by `set_presses`.
    presses: Cell<beui_types::Presses>,
    pub claims: RefCell<Vec<Claim>>,
    pub pointer_locked: Cell<bool>,
    pub every_sample: Cell<bool>,
    pub grabs_pointer: Cell<bool>,
    /// Whether it hears a wheel before anything inside it: its wheel listener captures.
    pub takes_wheel: Cell<bool>,
    pub keyboard: Cell<SoftKeyboard>,
    /// The movement its finger claim takes (`set_claim`). A finger settles on it by
    /// `settle_finger`, as natively.
    moves: Cell<FingerMoves>,
    /// Whether its finger claim takes a finger held still past `LONG_PRESS_DELAY`
    /// (`FingerClaim::hold`), and where on the node.
    hold: Cell<bool>,
    within: RefCell<Area>,
    /// Told when `moves` or `presses` changes, to attach or drop the listeners of a node that
    /// times a hold.
    changed: RefCell<Option<Rc<dyn Fn()>>>,
}

impl Switches {
    pub fn set_claim(&self, moves: FingerMoves, hold: bool, within: Area) {
        *self.within.borrow_mut() = within;
        let moved = self.moves.replace(moves) != moves;
        let held = self.hold.replace(hold) != hold;
        if moved || held {
            self.tell_changed();
        }
    }

    pub fn set_presses(&self, presses: beui_types::Presses) {
        if self.presses.replace(presses) != presses {
            self.tell_changed();
        }
    }

    fn tell_changed(&self) {
        let changed = self.changed.borrow().clone();
        if let Some(changed) = changed {
            changed();
        }
    }
}

pub fn covers(area: &Area, local: Pos2) -> bool {
    match area {
        Area::Whole => true,
        Area::Within(region) => region.contains(local),
        Area::Nowhere | Area::CaretHandles | Area::Text => false,
    }
}

pub fn lock_pointer(node: NodeId, locked: bool) {
    #[cfg(target_arch = "wasm32")]
    web::lock_pointer(node, locked);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (node, locked);
}

pub fn decorate(node: NodeId, handlers: Handlers, switches: Rc<Switches>) {
    #[cfg(target_arch = "wasm32")]
    web::decorate(node, handlers, switches);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (node, handlers, switches);
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use be_lib_ui_types::input::scrolled;
    use beui_types::input::{
        ImeEvent, Input, KeyPress, PointerButton, PointerInput, PointerPhase, PointerPress,
        PointerStage, ScrollGesture, WheelInput, ZoomGesture,
    };
    use beui_types::{
        Direction, FingerMoves, Pos2, Rect, Vec2, WindowId, pos2, settle_finger, vec2,
    };
    use wasm_bindgen::JsCast;

    use super::{Handlers, Switches};

    use crate::dom::Listener;
    use crate::node::NodeId;

    struct State {
        node: NodeId,
        handlers: Handlers,
        switches: Rc<Switches>,
        pressed: Cell<Option<i32>>,
        pointed: Cell<bool>,
        held: Cell<Option<(i32, PointerButton)>>,
        pinch: RefCell<beui_web_input::wheel::Pinch>,
        composed: RefCell<String>,
        last_press: RefCell<Option<PointerPress>>,
        /// The last press it owned, of all counted, and how many clicks that was of it: a press
        /// counts again only for who heard the last, as natively.
        clicked: Cell<(u64, u32)>,
        activating: Cell<bool>,
        release: RefCell<Vec<Listener>>,
        /// Where the press went down, which a finger settles from (`watch_owned`).
        origin: Cell<Option<Pos2>>,
        /// A finger held on a node that takes it after a hold: its pointer, where it went
        /// down, the press, and whether the hold has passed, after which the browser may no
        /// longer pan.
        holding: RefCell<Option<(i32, Pos2, PointerPress)>>,
        hold_passed: Cell<bool>,
        hold: Cell<Option<crate::frame::Timer>>,
        /// The pointer of a primary press this node owns that has not ended yet: the browser's
        /// click ends it, or, when none follows its release, a cancel (`end_owned`).
        owning: Cell<Option<i32>>,
        /// Whether the browser's next click or `contextmenu` is not the node's: its owned press
        /// already ended, as a release the owner had taken the pointer for.
        swallows_click: Cell<bool>,
        /// Whether the last press on this node was left to a control inside it.
        left: Cell<bool>,
        /// Whether the owner of the press took its pointer, answering a move: its release is
        /// then its end, not the click after it.
        taken: Cell<bool>,
        /// Whether a finger the node owns has settled on an axis its claim takes.
        settled: Cell<bool>,
        /// A finger the node listens to that has yet to settle on an axis, and where it went down.
        unsettled: Cell<Option<(i32, Pos2)>>,
        /// Ends an owned press released over the node once its click has had the chance to come.
        awaiting: Cell<Option<crate::frame::Timer>>,
        /// The listeners `attach_hold` gave, and the element they are on.
        hold_listeners: RefCell<Option<(web_sys::Element, Vec<Listener>)>>,
    }

    /// How far a finger moves before it settles on an axis, as natively.
    fn threshold(at: &PointerPress) -> f32 {
        match at.touch {
            true => beui_types::input::TOUCH_DRAG_THRESHOLD,
            false => beui_types::input::DRAG_THRESHOLD,
        }
    }

    /// How long an owned finger's press released over its node waits for the browser's click
    /// before it ends with a cancel.
    const TAP_CLICK_GRACE: std::time::Duration = std::time::Duration::from_millis(300);

    pub(super) fn lock_pointer(node: NodeId, locked: bool) {
        let (Some(element), Some(document)) = (crate::dom::element(node), crate::dom::document())
        else {
            return;
        };
        let holds = document.pointer_lock_element().as_ref() == Some(&element);
        match (locked, holds) {
            (true, false) => element.request_pointer_lock(),
            (false, true) => document.exit_pointer_lock(),
            _ => {}
        }
    }

    fn origin() -> Pos2 {
        crate::run::root()
            .and_then(crate::dom::dom)
            .and_then(|dom| dom.dyn_into::<web_sys::Element>().ok())
            .map(|root| {
                let rect = root.get_bounding_client_rect();
                pos2(rect.left() as f32, rect.top() as f32)
            })
            .unwrap_or(Pos2::ZERO)
    }

    struct Placed {
        pos: Pos2,
        local: Pos2,
        size: Vec2,
    }

    fn placed(element: &web_sys::Element, x: f64, y: f64) -> Placed {
        let rect = element.get_bounding_client_rect();
        let origin = origin();
        let client = pos2(x as f32, y as f32);
        Placed {
            pos: pos2(client.x - origin.x, client.y - origin.y),
            local: pos2(client.x - rect.left() as f32, client.y - rect.top() as f32),
            size: vec2(rect.width() as f32, rect.height() as f32),
        }
    }

    fn modifiers(event: &web_sys::MouseEvent) -> beui_types::Modifiers {
        beui_web_input::keys::modifiers(
            event.alt_key(),
            event.ctrl_key(),
            event.meta_key(),
            event.shift_key(),
        )
    }

    fn note_pressed(event: &web_sys::MouseEvent, pointer: Option<&str>) {
        use crate::page::Pressed;

        let pressed = match pointer {
            Some("touch") => Pressed::Finger,
            Some("pen") => Pressed::Pen,
            Some("mouse") => Pressed::Mouse,
            // A click nothing was pressed for is a key's, which was told of as it went down, or a
            // screen reader's.
            _ if event.detail() == 0 && !crate::page::keyed() => Pressed::Nothing,
            _ => return,
        };
        crate::page::note_pressed(pressed);
    }

    fn press(element: &web_sys::Element, event: &web_sys::MouseEvent) -> PointerPress {
        let at = placed(element, event.client_x().into(), event.client_y().into());
        let pointer = event
            .dyn_ref::<web_sys::PointerEvent>()
            .map(web_sys::PointerEvent::pointer_type);
        let touch = pointer.as_deref() == Some("touch");
        note_pressed(event, pointer.as_deref());
        PointerPress {
            window: WindowId::MAIN,
            pos: at.pos,
            local: at.local,
            size: at.size,
            fraction: vec2(
                if at.size.x > 0.0 {
                    at.local.x / at.size.x
                } else {
                    0.0
                },
                if at.size.y > 0.0 {
                    at.local.y / at.size.y
                } else {
                    0.0
                },
            ),
            clicks: CLICKS.with(|clicks| clicks.borrow().counter.clicks().max(1)),
            modifiers: modifiers(event),
            touch,
            pen: None,
            predicted: None,
            time: crate::frame::now(),
            pointer: crate::drags::pointer_of(event.dyn_ref::<web_sys::PointerEvent>()),
        }
    }

    /// The primary presses counted, by the window's own listeners: a node hears no `pointerup` of
    /// a press the browser ends with a click.
    #[derive(Default)]
    struct Clicks {
        counter: beui_types::input::ClickCounter,
        /// How many presses there have been.
        presses: u64,
        listeners: Vec<Listener>,
    }

    thread_local! {
        static CLICKS: RefCell<Clicks> = RefCell::default();
    }

    fn count_clicks() {
        let counting = CLICKS.with(|clicks| !clicks.borrow().listeners.is_empty());
        let Some(window) = crate::dom::window().filter(|_| !counting) else {
            return;
        };
        let names = ["pointerdown", "pointermove", "pointerup", "pointercancel"];
        let listeners = names.map(|name| crate::dom::listen(window.as_ref(), name, true, count));
        CLICKS.with(|clicks| clicks.borrow_mut().listeners = listeners.into());
    }

    fn count(event: web_sys::PointerEvent) {
        let finger = event.pointer_type() == "touch";
        if finger && !event.is_primary() {
            return;
        }
        let pos = Pos2::new(event.client_x() as f32, event.client_y() as f32);
        let now = crate::frame::now();
        CLICKS.with(|clicks| {
            let clicks = &mut *clicks.borrow_mut();
            let counter = &mut clicks.counter;
            match event.type_().as_str() {
                "pointerdown" if event.button() == 0 => {
                    let window = beui_types::WindowId::MAIN;
                    match finger {
                        true => counter.count_tap(pos, window, now),
                        false => counter.count(pos, window, now),
                    };
                    clicks.presses += 1;
                }
                "pointermove" if finger => counter.finger_moved(pos),
                "pointerup" if finger => counter.finger_lifted(false, now),
                "pointercancel" if finger => counter.finger_lifted(true, now),
                _ => {}
            }
        });
    }

    fn button(button: i16) -> Option<PointerButton> {
        match button {
            0 => Some(PointerButton::Primary),
            1 => Some(PointerButton::Middle),
            2 => Some(PointerButton::Secondary),
            3 => Some(PointerButton::Back),
            4 => Some(PointerButton::Forward),
            _ => None,
        }
    }

    fn pointer_input(
        element: &web_sys::Element,
        event: &web_sys::PointerEvent,
        stage: PointerStage,
    ) -> PointerInput {
        let at = placed(element, event.client_x().into(), event.client_y().into());
        let pointer = crate::drags::pointer_of(Some(event));
        PointerInput {
            pointer,
            button: button(event.button()),
            stage,
            pos: at.pos,
            local: at.local,
            size: at.size,
            scale: 1.0,
            inside: at.local.x >= 0.0
                && at.local.y >= 0.0
                && at.local.x <= at.size.x
                && at.local.y <= at.size.y,
            strayed: false,
            modifiers: modifiers(event),
            time: crate::frame::now(),
            settles: None,
            unclaimed: false,
            press: None,
        }
    }

    impl State {
        /// The press `event` is, as its owner hears it (`PointerInput::press`), at `stage` with
        /// `button`.
        fn owned_input(
            &self,
            element: &web_sys::Element,
            event: &web_sys::MouseEvent,
            button: PointerButton,
            stage: PointerStage,
            inside: Option<bool>,
        ) -> PointerInput {
            let mut at = press(element, event);
            // A click with no press before it (the keyboard's, a screen reader's) is one click.
            if event.type_() == "click" && event.detail() == 0 {
                at.clicks = 1;
            } else if button == PointerButton::Primary {
                at.clicks = self.clicked.get().1.max(1);
            }
            PointerInput {
                pointer: at.pointer,
                button: Some(button),
                stage,
                pos: at.pos,
                local: at.local,
                size: at.size,
                scale: 1.0,
                inside: inside.unwrap_or(
                    at.local.x >= 0.0
                        && at.local.y >= 0.0
                        && at.local.x <= at.size.x
                        && at.local.y <= at.size.y,
                ),
                strayed: false,
                modifiers: at.modifiers,
                time: at.time,
                settles: None,
                unclaimed: false,
                press: Some(at),
            }
        }

        /// Hands this node the press `event` is, when it takes `button`'s presses
        /// (projects/be3/decisions/beui_presses_are_declared_and_press_recognises_them.md), and says whether
        /// it answered.
        fn own(
            &self,
            element: &web_sys::Element,
            event: &web_sys::MouseEvent,
            button: PointerButton,
            stage: PointerStage,
            inside: Option<bool>,
        ) -> bool {
            let presses = self.switches.presses.get();
            let takes = match button {
                PointerButton::Primary => presses.primary,
                PointerButton::Secondary => presses.secondary,
                PointerButton::Middle => presses.middle,
                PointerButton::Back | PointerButton::Forward | PointerButton::Other(_) => false,
            };
            if !takes || self.handlers.on_pointer.is_empty() {
                return false;
            }
            self.handlers
                .on_pointer
                .call(self.owned_input(element, event, button, stage, inside))
        }

        /// Whether a finger held still on this node is kept by it: its claim holds, and it
        /// owns the presses it hears.
        fn keeps_hold(&self) -> bool {
            self.switches.hold.get()
                && self.switches.presses.get().primary
                && !self.handlers.on_pointer.is_empty()
        }

        /// Whether this node keeps the finger it is timing a hold of: one that landed where
        /// its claim holds.
        fn keeps_held(&self) -> bool {
            self.keeps_hold()
                && !self.left.get()
                && self.holding.borrow().as_ref().is_some_and(|(_, _, press)| {
                    super::covers(&self.switches.within.borrow(), press.local)
                })
        }

        /// Whether a finger held still on this node is a secondary press it takes: timed here,
        /// as natively, not taken from the browser's `contextmenu`.
        fn times_secondary(&self) -> bool {
            self.switches.presses.get().secondary && !self.handlers.on_pointer.is_empty()
        }

        /// Whether this node times a finger's hold: it keeps a held finger, or takes the hold
        /// as a secondary press.
        fn times_hold(&self) -> bool {
            self.keeps_hold() || self.times_secondary()
        }

        /// Hands the owner of the held press its `PointerStage::Held`: with the primary button
        /// for an owner that keeps the finger, the secondary for one that takes it as a
        /// secondary press.
        fn tell_held(&self, press: PointerPress, button: PointerButton) -> bool {
            self.handlers.on_pointer.call(PointerInput {
                pointer: press.pointer,
                button: Some(button),
                stage: PointerStage::Held,
                pos: press.pos,
                local: press.local,
                size: press.size,
                scale: 1.0,
                inside: true,
                strayed: false,
                modifiers: press.modifiers,
                time: crate::frame::now(),
                settles: None,
                unclaimed: false,
                press: Some(press),
            })
        }

        /// Attaches the listeners of a node that times a hold (`times_hold`) to its element while
        /// it does, and drops them when it stops or its element changes.
        fn sync_hold(self: &Rc<Self>) {
            let element = self.element().filter(|_| self.times_hold());
            let mut attached = self.hold_listeners.borrow_mut();
            if attached.as_ref().map(|(held, _)| held) == element.as_ref() {
                return;
            }
            *attached = element.map(|element| {
                let listeners = attach_hold(self, &element);
                (element, listeners)
            });
            let dropped = attached.is_none();
            drop(attached);
            if dropped {
                self.let_go_of_hold();
            }
        }

        /// A finger held still past the long-press delay on a node that times it: the hold is
        /// settled among every owner of its press (`settle_hold`).
        fn hold_passes(&self) {
            let Some((pointer, _, _)) = self.holding.borrow().clone() else {
                return;
            };
            settle_hold(pointer);
            beui_reactive::flush();
        }

        fn let_go_of_hold(&self) {
            self.holding.borrow_mut().take();
            self.hold_passed.set(false);
            if let Some(timer) = self.hold.take() {
                timer.stop();
                self.hold.set(Some(timer));
            }
        }

        fn element(&self) -> Option<web_sys::Element> {
            crate::dom::dom(self.node).and_then(|dom| dom.dyn_into().ok())
        }

        fn hits(&self, element: &web_sys::Element, event: &web_sys::MouseEvent) -> bool {
            let at = placed(element, event.client_x().into(), event.client_y().into());
            match &*self.switches.hit_area.borrow() {
                beui_types::region::Area::Whole => true,
                beui_types::region::Area::Within(region) => region.contains(at.local),
                beui_types::region::Area::Nowhere
                | beui_types::region::Area::CaretHandles
                | beui_types::region::Area::Text => false,
            }
        }

        fn forward(&self, event: &web_sys::PointerEvent, stage: PointerStage) -> bool {
            if self.handlers.on_forward.is_empty() {
                return false;
            }
            let Some(element) = self.element() else {
                return false;
            };
            let input = pointer_input(&element, event, stage);
            let button = input.button.unwrap_or(PointerButton::Primary);
            let phase = match stage {
                PointerStage::Down => {
                    let _ = element.set_pointer_capture(event.pointer_id());
                    PointerPhase::Down(button)
                }
                PointerStage::Move => PointerPhase::Move,
                PointerStage::Up => PointerPhase::Up(button),
                PointerStage::Cancel => PointerPhase::Cancel,
                PointerStage::Held => return false,
            };
            let rect = Rect::from_min_size(input.pos - input.local.to_vec2(), input.size);
            let event = beui_types::input::PointerEvent {
                pointer: input.pointer,
                window: WindowId::MAIN,
                phase,
                pos: input.pos,
                over: None,
                modifiers: input.modifiers,
                clicks: 1,
                force: None,
                pen: None,
                predicted: None,
                time: input.time,
                source: 0,
                rested: false,
            };
            self.handlers.on_forward.call(super::ForwardedInput {
                events: vec![beui_types::forward::Forwarded::Pointer { event, over: None }],
                rect,
                hovered: input.inside,
                focused: false,
                pointer: Some(input.pos),
                modifiers: input.modifiers,
            });
            true
        }

        fn pointer(&self, event: &web_sys::PointerEvent, stage: PointerStage) -> bool {
            if self.forward(event, stage) {
                return true;
            }
            if self.handlers.on_pointer.is_empty() {
                return false;
            }
            let Some(element) = self.element() else {
                return false;
            };
            let mut input = pointer_input(&element, event, stage);
            if stage == PointerStage::Move && event.buttons() == 0 {
                self.held.set(None);
            }
            if let Some((pointer, button)) = self.held.get()
                && pointer == event.pointer_id()
                && stage != PointerStage::Down
            {
                input.button = Some(button);
                if stage != PointerStage::Move {
                    self.held.set(None);
                }
            }
            if event.pointer_type() == "touch" {
                input.settles = self.finger_settles(event.pointer_id(), stage, input.pos);
                // The moves bubble, innermost first, and what an answer keeps them from cannot
                // refuse them later: there is one round, the last.
                input.unclaimed = input.settles.is_some();
            }
            let button = input.button;
            let settles = input.settles;
            let taken = self.handlers.on_pointer.call(input);
            if let Some(axis) = settles.filter(|_| taken) {
                cancel_owners(event.pointer_id(), axis);
            }
            if stage == PointerStage::Down
                && taken
                && let Some(button) = button
            {
                self.held.set(Some((event.pointer_id(), button)));
                if button != PointerButton::Primary {
                    let _ = element.set_pointer_capture(event.pointer_id());
                    event.prevent_default();
                }
            }
            taken
        }

        /// The axis a finger the node listens to settles on with this move, where its claim keeps
        /// the browser from panning along that.
        fn finger_settles(
            &self,
            pointer: i32,
            stage: PointerStage,
            pos: Pos2,
        ) -> Option<Direction> {
            if stage != PointerStage::Move {
                let down = stage == PointerStage::Down;
                self.unsettled.set(down.then_some((pointer, pos)));
                return None;
            }
            let (_, origin) = (self.unsettled.get()).filter(|(finger, _)| *finger == pointer)?;
            let slop = beui_types::input::TOUCH_DRAG_THRESHOLD;
            let settled = settle_finger(pos - origin, slop, &[self.switches.moves.get()])?;
            self.unsettled.set(None);
            settled.claimant.map(|_| settled.axis)
        }

        fn ime_events(&self, events: Vec<Input>) {
            for event in events {
                let Input::Ime(event) = event else {
                    continue;
                };
                if !self.handlers.on_ime.is_empty() {
                    self.handlers.on_ime.call(event);
                    continue;
                }
                let typed = match event {
                    ImeEvent::SetComposingText(text) => {
                        *self.composed.borrow_mut() = text;
                        continue;
                    }
                    ImeEvent::CommitText(text) => {
                        self.composed.borrow_mut().clear();
                        text
                    }
                    ImeEvent::FinishComposing | ImeEvent::Disabled => {
                        std::mem::take(&mut *self.composed.borrow_mut())
                    }
                    _ => continue,
                };
                if !typed.is_empty() {
                    self.handlers.on_text.call(typed);
                }
            }
        }

        fn down(
            self: &Rc<Self>,
            element: &web_sys::Element,
            event: &web_sys::PointerEvent,
        ) -> bool {
            match (self.switches.press_focus.get(), self.takes_text()) {
                (true, true) => mark(event, TYPED_INTO),
                (true, false) => {}
                (false, _) if marked(event, TYPED_INTO) || on_field(event) => {}
                (false, _) => event.prevent_default(),
            }
            let mut done = self.pointer(event, PointerStage::Down);
            if event.button() == 0 {
                self.pressed.set(Some(event.pointer_id()));
                let at = press(element, event);
                *self.last_press.borrow_mut() = Some(at.clone());
                self.origin.set(Some(at.pos));
                // A node that grabs the pointer takes it from its press.
                if self.switches.grabs_pointer.get() {
                    let _ = element.set_pointer_capture(event.pointer_id());
                }
                self.watch_release(element, event.pointer_id());
                if self.switches.pointer_locked.get() {
                    element.request_pointer_lock();
                }
                if self.switches.keyboard.get() == beui_types::SoftKeyboard::OnPress
                    && self.takes_text()
                {
                    crate::ime::show_keyboard(true);
                }
                self.swallows_click.set(false);
                let mut presses = self.switches.presses.get();
                self.left.set(self.left_to_control(event));
                if self.left.get() {
                    // What is left to the control is its click, not a hold that nothing keeps.
                    (presses.primary, presses.middle) = (false, false);
                }
                if !presses.is_none() && !self.handlers.on_pointer.is_empty() {
                    own_press(self, event);
                }
                if presses.primary && !self.handlers.on_pointer.is_empty() {
                    self.end_owned();
                    self.owning.set(Some(event.pointer_id()));
                    self.taken.set(false);
                    self.settled.set(false);
                    self.watch_owned(element, event.pointer_id());
                }
                if presses.primary {
                    self.own(
                        element,
                        event,
                        PointerButton::Primary,
                        PointerStage::Down,
                        None,
                    );
                }
                if super::covers(&self.switches.capture_presses.borrow(), at.local) {
                    done = true;
                }
            }
            done
        }

        /// Whether `event`, a press or a click, is on a control inside this node that it is left
        /// to (`Switches::leaves_controls`). Tells the nodes around this one, if it is a control.
        fn left_to_control(&self, event: &web_sys::Event) -> bool {
            if self.switches.leaves_controls.get() {
                return marked(event, ON_CONTROL);
            }
            if self.switches.control.get() {
                mark(event, ON_CONTROL);
            }
            false
        }

        fn watch_release(self: &Rc<Self>, element: &web_sys::Element, pointer: i32) {
            let Some(window) = crate::dom::window() else {
                return;
            };
            let mut release = self.release.borrow_mut();
            release.clear();
            for (name, stage) in [
                ("pointerup", PointerStage::Up),
                ("pointercancel", PointerStage::Cancel),
            ] {
                let held = Rc::downgrade(self);
                let element = element.clone();
                release.push(crate::dom::listen(
                    window.as_ref(),
                    name,
                    true,
                    move |event: web_sys::PointerEvent| {
                        let Some(held) = held.upgrade() else {
                            return;
                        };
                        let reaches = event
                            .target()
                            .and_then(|target| target.dyn_into::<web_sys::Node>().ok())
                            .is_some_and(|target| element.contains(Some(&target)));
                        if event.pointer_id() == pointer && !reaches {
                            held.released(pointer, stage, false, Some(&event));
                        }
                    },
                ));
            }
        }

        /// Hands the owner of a press each move of its pointer, wherever it goes, from the
        /// window, as natively (every sample under `every_sample`); an owner that answers a move
        /// takes the pointer, which is captured to its element
        /// (projects/be3/decisions/beui_drags_are_recognised_in_unstyled.md). The listener goes with the
        /// press (`released`).
        fn watch_owned(self: &Rc<Self>, element: &web_sys::Element, pointer: i32) {
            let Some(window) = crate::dom::window() else {
                return;
            };
            let held = Rc::downgrade(self);
            let element = element.clone();
            let moved = crate::dom::listen(
                window.as_ref(),
                "pointermove",
                true,
                move |event: web_sys::PointerEvent| {
                    let Some(held) = held.upgrade() else {
                        return;
                    };
                    if event.pointer_id() != pointer || held.owning.get() != Some(pointer) {
                        return;
                    }
                    let samples: Vec<web_sys::PointerEvent> = match held.switches.every_sample.get()
                    {
                        true => crate::dom::call(event.as_ref(), "getCoalescedEvents", &[])
                            .map(|samples| {
                                js_sys::Array::from(&samples)
                                    .iter()
                                    .filter_map(|sample| sample.dyn_into().ok())
                                    .collect()
                            })
                            .filter(|samples: &Vec<web_sys::PointerEvent>| !samples.is_empty())
                            .unwrap_or_else(|| vec![event.clone()]),
                        false => vec![event.clone()],
                    };
                    if event.pointer_type() == "touch"
                        && let Some(origin) = held.origin.get()
                        && (press(&element, &event).pos - origin).length()
                            >= beui_types::input::TOUCH_DRAG_THRESHOLD
                    {
                        OWNERS.with(|owners| {
                            if let Some(owners) = owners.borrow_mut().get_mut(&pointer) {
                                owners.moved = true;
                            }
                        });
                    }
                    for sample in &samples {
                        // A finger settles as natively (`settle_finger`): on an axis this node's
                        // claim does not take, it lets the finger go and hears a cancel, so a
                        // contender around it takes the moves that follow.
                        let moves = held.switches.moves.get();
                        if sample.pointer_type() == "touch"
                            && moves != FingerMoves::None
                            && !held.settled.get()
                            && !held.hold_passed.get()
                            && let Some(origin) = held.origin.get()
                        {
                            let at = press(&element, sample);
                            match settle_finger(at.pos - origin, threshold(&at), &[moves]) {
                                None => {}
                                Some(settled) if settled.claimant.is_some() => {
                                    held.settled.set(true)
                                }
                                Some(_) => {
                                    held.lose_finger(&element);
                                    beui_reactive::flush();
                                    return;
                                }
                            }
                        }
                        let input = held.owned_input(
                            &element,
                            sample,
                            PointerButton::Primary,
                            PointerStage::Move,
                            None,
                        );
                        if held.handlers.on_pointer.call(input) {
                            held.taken.set(true);
                            if !element.has_pointer_capture(pointer) {
                                let _ = element.set_pointer_capture(pointer);
                            }
                        }
                    }
                    beui_reactive::flush();
                },
            );
            self.release.borrow_mut().push(moved);
        }

        /// Gives up a finger that settled on an axis this node does not take.
        fn lose_finger(&self, element: &web_sys::Element) {
            let Some(pointer) = self.pressed.get() else {
                return;
            };
            if element.has_pointer_capture(pointer) {
                let _ = element.release_pointer_capture(pointer);
            }
            self.released(pointer, PointerStage::Cancel, false, None);
        }

        /// Ends the press of `pointer`; `over` says whether it was released over the node, where
        /// the browser may follow it with a click.
        fn released(
            &self,
            pointer: i32,
            stage: PointerStage,
            over: bool,
            event: Option<&web_sys::PointerEvent>,
        ) {
            drop(std::mem::take(&mut *self.release.borrow_mut()));
            if self.pressed.get() != Some(pointer) {
                return;
            }
            self.pressed.set(None);
            OWNERS.with(|owners| {
                let mut owners = owners.borrow_mut();
                if let Some(held) = owners.get_mut(&pointer) {
                    held.owners
                        .retain(|owner| !std::ptr::eq(owner.as_ptr(), self as *const State));
                    if held.owners.is_empty() {
                        owners.remove(&pointer);
                    }
                }
            });
            // A press its owner took the pointer of ends with its release, wherever that is,
            // and the browser's click after it is not another press; so does a finger held
            // past the long-press delay that no owner took the hold of, since a phone's browser
            // sends no click after a long press.
            let held_long = self.last_press.borrow().as_ref().is_some_and(|press| {
                press.touch
                    && crate::frame::now().saturating_duration_since(press.time)
                        >= beui_types::input::LONG_PRESS_DELAY
            });
            if let (PointerStage::Up, Some(event), Some(element)) = (stage, event, self.element())
                && (self.taken.get() || (over && held_long))
                && self.owning.get() == Some(pointer)
            {
                self.owning.set(None);
                self.handlers.on_pointer.call(self.owned_input(
                    &element,
                    event,
                    PointerButton::Primary,
                    PointerStage::Up,
                    None,
                ));
                self.swallows_click.set(true);
                if let Some(timer) = self.awaiting.get() {
                    timer.restart(TAP_CLICK_GRACE);
                }
                return;
            }
            match (stage, over) {
                (PointerStage::Cancel, _) | (_, false) => {
                    self.swallows_click.set(false);
                    self.end_owned();
                }
                // Its click, if one comes: a mouse's or pen's in the same task as its release,
                // before the next frame; a finger's tap's after the browser has handled the
                // touch (Chrome on Android after its ack, Safari later still), so a frame may
                // run first. The next press ends it sooner (`down`).
                (_, true) => {
                    let waits = self.owning.get() == Some(pointer) || self.swallows_click.get();
                    let touch = self
                        .last_press
                        .borrow()
                        .as_ref()
                        .is_some_and(|press| press.touch);
                    let grace = match touch {
                        true => TAP_CLICK_GRACE,
                        false => std::time::Duration::ZERO,
                    };
                    if let Some(timer) = self.awaiting.get().filter(|_| waits) {
                        timer.restart(grace);
                    }
                }
            }
        }

        /// Ends the owned press no click ended with a cancel, so every press an owner hears go
        /// down ends, as natively.
        fn end_owned(&self) {
            if let Some(timer) = self.awaiting.get() {
                timer.stop();
            }
            if self.owning.take().is_none() {
                return;
            }
            let Some(press) = self.last_press.borrow().clone() else {
                return;
            };
            self.handlers.on_pointer.call(PointerInput {
                pointer: press.pointer,
                button: Some(PointerButton::Primary),
                stage: PointerStage::Cancel,
                pos: press.pos,
                local: press.local,
                size: press.size,
                scale: 1.0,
                inside: false,
                strayed: false,
                modifiers: press.modifiers,
                time: crate::frame::now(),
                settles: None,
                unclaimed: false,
                press: Some(press),
            });
        }

        fn claims(&self, element: &web_sys::Element, event: &web_sys::PointerEvent) -> bool {
            let claims = self.switches.claims.borrow();
            if claims.is_empty() {
                return false;
            }
            let at = placed(element, event.client_x().into(), event.client_y().into());
            let held = modifiers(event);
            let button = button(event.button()).unwrap_or(PointerButton::Primary);
            claims
                .iter()
                .any(|claim| claim.takes(held, button) && super::covers(&claim.area, at.local))
        }

        fn takes_text(&self) -> bool {
            self.switches.ime.get() || !self.handlers.on_text.is_empty()
        }
    }

    const POINTING: [&str; 7] = [
        "pointerdown",
        "pointermove",
        "pointerup",
        "pointercancel",
        "click",
        "auxclick",
        "contextmenu",
    ];

    fn from_overlay_within(element: &web_sys::Element, event: &web_sys::Event) -> bool {
        let mut at = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok());
        while let Some(current) = at {
            if current == *element {
                return false;
            }
            if current.matches(".beui-overlay").unwrap_or(false) {
                return true;
            }
            at = current.parent_element();
        }
        false
    }

    fn handled(event: &web_sys::Event, handled: bool) {
        if handled {
            event.prevent_default();
            event.stop_propagation();
        }
        beui_reactive::flush();
    }

    /// Listens for `name` on `element` for `node`, as long as `node` is in the document; a
    /// pointer event from an overlay opened inside it is not its own.
    fn listen_on(
        node: NodeId,
        element: &web_sys::Element,
        name: &str,
        handler: Box<dyn Fn(web_sys::Event)>,
    ) -> Listener {
        listen_in_phase(node, element, name, false, handler)
    }

    /// `listen_on`, capturing the event on its way in when `capture`.
    fn listen_in_phase(
        node: NodeId,
        element: &web_sys::Element,
        name: &str,
        capture: bool,
        handler: Box<dyn Fn(web_sys::Event)>,
    ) -> Listener {
        let pointing = POINTING.contains(&name);
        let held = element.clone();
        crate::dom::listen(
            element.as_ref(),
            name,
            capture,
            move |event: web_sys::Event| {
                if !crate::document::contains(node) {
                    return;
                }
                if pointing && from_overlay_within(&held, &event) {
                    return;
                }
                handler(event);
            },
        )
    }

    /// Whether `event` is the click some browsers send after a finger lifts whose hold was a
    /// secondary press or was kept. It is nobody's, not even what the press opened under the
    /// finger or the browser's, which would follow a link or submit a form.
    fn after_hold(event: &web_sys::MouseEvent) -> bool {
        event
            .dyn_ref::<web_sys::PointerEvent>()
            .is_some_and(|event| HELD.get() == Some(event.pointer_id()))
    }

    /// The owners of each pressing pointer, innermost first, which its hold is settled among
    /// once, as natively.
    #[derive(Default)]
    struct Owners {
        owners: Vec<std::rc::Weak<State>>,
        settled: bool,
        /// Whether the finger moved past the drag threshold, after which it is a drag, never a
        /// hold, whichever owner's timer comes due.
        moved: bool,
    }

    impl Owners {
        fn upgraded(&self) -> Vec<Rc<State>> {
            let owners = self.owners.iter();
            owners.filter_map(std::rc::Weak::upgrade).collect()
        }
    }

    thread_local! {
        /// The last finger whose hold was a secondary press or was kept.
        static HELD: Cell<Option<i32>> = const { Cell::new(None) };
        static OWNERS: RefCell<std::collections::HashMap<i32, Owners>> = RefCell::default();
    }

    /// Set on a press by the first, innermost, owner that hears it go down, which starts its
    /// pointer's owners afresh.
    const OWNED: &str = "beuiOwned";

    /// Set on a press by a node typed into, which takes the focus inside one whose presses
    /// leave it.
    const TYPED_INTO: &str = "beuiTypedInto";

    /// Marks a press or a click on a control (`Switches::control`).
    const ON_CONTROL: &str = "beuiOnControl";

    fn marked(event: &web_sys::Event, mark: &str) -> bool {
        js_sys::Reflect::get(event, &mark.into()).is_ok_and(|held| held.is_truthy())
    }

    /// Whether `event` is on a field of the browser's own, which is no node's to mark.
    fn on_field(event: &web_sys::Event) -> bool {
        event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|target| target.matches("input, textarea").unwrap_or(false))
    }

    fn mark(event: &web_sys::Event, mark: &str) {
        let _ = js_sys::Reflect::set(event, &mark.into(), &true.into());
    }

    /// Notes `state` an owner of `event`'s press, after those inside it.
    fn own_press(state: &Rc<State>, event: &web_sys::PointerEvent) {
        let pointer = event.pointer_id();
        let first = !marked(event, OWNED);
        mark(event, OWNED);
        if first {
            HELD.set(None);
        }
        OWNERS.with(|owners| {
            let mut owners = owners.borrow_mut();
            let held = owners.entry(pointer).or_default();
            if first {
                *held = Owners::default();
            }
            // A node that is the press's target hears it go down from both its capturing and
            // its bubbling listener.
            let known = held
                .owners
                .iter()
                .any(|owner| std::ptr::eq(owner.as_ptr(), Rc::as_ptr(state)));
            if !known {
                held.owners.push(Rc::downgrade(state));
            }
        });
        let (press, count) = CLICKS.with(|clicks| {
            let clicks = clicks.borrow();
            (clicks.presses, clicks.counter.clicks())
        });
        let (last, clicks) = state.clicked.get();
        if last != press {
            let again = count > 1 && last + 1 == press;
            let clicks = if again { (clicks + 1).min(count) } else { 1 };
            state.clicked.set((press, clicks));
        }
    }

    /// Takes the press of a finger that a listener took along `axis` from its owners that do not
    /// take that, as natively.
    fn cancel_owners(pointer: i32, axis: Direction) {
        let owners = OWNERS.with(|owners| owners.borrow().get(&pointer).map(Owners::upgraded));
        for owner in owners.into_iter().flatten() {
            if !owner.switches.moves.get().takes(axis)
                && let Some(element) = owner.element()
            {
                owner.lose_finger(&element);
            }
        }
    }

    /// Settles a finger held still past the long-press delay, once for its pointer
    /// (projects/be3/decisions/beui_drags_are_recognised_in_unstyled.md): the innermost owner that keeps a
    /// held finger takes it, hears `Held` with the primary button, and the others lose the
    /// press; with none, every owner loses the press and every one that takes secondary presses
    /// hears `Held` with the secondary button, innermost first until one takes it; with neither,
    /// the hold does nothing, and lifting clicks.
    fn settle_hold(pointer: i32) {
        let owners: Vec<Rc<State>> = OWNERS.with(|owners| {
            let mut owners = owners.borrow_mut();
            match owners.get_mut(&pointer) {
                Some(held) if !held.settled && !held.moved => {
                    held.settled = true;
                    held.upgraded()
                }
                _ => Vec::new(),
            }
        });
        // A timer come due after an owner took the pointer, or after an inner node kept its
        // moves from the rest, is stale: the press is a drag.
        if owners.iter().any(|owner| owner.taken.get()) {
            return;
        }
        let held = |state: &Rc<State>| state.holding.borrow().as_ref().map(|(_, _, press)| *press);
        if let Some(keeper) = owners.iter().find(|owner| owner.keeps_held()) {
            for owner in owners.iter().filter(|owner| !Rc::ptr_eq(owner, keeper)) {
                owner.let_go_of_hold();
                owner.end_owned();
            }
            // The finger is the keeper's from now on: the browser may no longer pan with it, and
            // no click follows it for the owners inside.
            HELD.set(Some(pointer));
            keeper.hold_passed.set(true);
            if let Some(press) = held(keeper) {
                keeper.tell_held(press, PointerButton::Primary);
            }
            return;
        }
        let takers: Vec<(Rc<State>, PointerPress)> = owners
            .iter()
            .filter(|owner| owner.times_secondary())
            .filter_map(|owner| Some((Rc::clone(owner), held(owner)?)))
            .collect();
        if takers.is_empty() {
            return;
        }
        // The hold is a secondary press: the press it began ends for every owner, and no click
        // follows it.
        HELD.set(Some(pointer));
        for owner in &owners {
            owner.let_go_of_hold();
            owner.end_owned();
        }
        for (taker, press) in takers {
            if taker.tell_held(press, PointerButton::Secondary) {
                break;
            }
        }
    }

    /// The listeners of a node that keeps a held finger (`State::keeps_hold`) or takes it as a
    /// secondary press (`State::times_secondary`). The hold is timed here, on the frame clock,
    /// not taken from the browser's `contextmenu`, whose timing varies and which some browsers
    /// never fire for a finger; once a keeper keeps it, a non-passive `touchmove` keeps the
    /// browser from panning. They are attached only while the node times a hold, as a
    /// non-passive `touchmove` makes the browser wait on the page before it scrolls.
    fn attach_hold(state: &Rc<State>, element: &web_sys::Element) -> Vec<Listener> {
        let mut listeners = Vec::new();
        let node = state.node;
        let on = |name: &str, handler: Box<dyn Fn(web_sys::Event)>| {
            listen_on(node, element, name, handler)
        };
        let held = state.clone();
        listeners.push(on(
            "pointerdown",
            Box::new(move |event| {
                let (Some(event), Some(element)) =
                    (event.dyn_ref::<web_sys::PointerEvent>(), held.element())
                else {
                    return;
                };
                if event.pointer_type() != "touch" {
                    return;
                }
                // Every node that keeps a held finger or takes it as a secondary press times it;
                // the first to see it pass settles it for every owner of the press
                // (`settle_hold`).
                if !held.times_hold() {
                    return;
                }
                let at = press(&element, event);
                *held.holding.borrow_mut() = Some((event.pointer_id(), at.pos, at));
                held.hold_passed.set(false);
                if let Some(timer) = held.hold.take() {
                    timer.start(beui_types::input::LONG_PRESS_DELAY);
                    held.hold.set(Some(timer));
                }
            }),
        ));
        let held = state.clone();
        listeners.push(on(
            "pointermove",
            Box::new(move |event| {
                let (Some(event), Some(element)) =
                    (event.dyn_ref::<web_sys::PointerEvent>(), held.element())
                else {
                    return;
                };
                let moved = held
                    .holding
                    .borrow()
                    .as_ref()
                    .is_some_and(|(pointer, from, _)| {
                        *pointer == event.pointer_id()
                            && !held.hold_passed.get()
                            && (press(&element, event).pos - *from).length()
                                >= beui_types::input::TOUCH_DRAG_THRESHOLD
                    });
                if moved {
                    held.let_go_of_hold();
                }
            }),
        ));
        for name in ["pointerup", "pointercancel"] {
            let held = state.clone();
            listeners.push(on(
                name,
                Box::new(move |event| {
                    let ours = event
                        .dyn_ref::<web_sys::PointerEvent>()
                        .is_some_and(|event| {
                            held.holding
                                .borrow()
                                .as_ref()
                                .is_some_and(|(pointer, _, _)| *pointer == event.pointer_id())
                        });
                    if ours {
                        held.let_go_of_hold();
                    }
                }),
            ));
        }
        // Only a node that keeps a held finger keeps the browser from panning after it: a non-passive
        // `touchmove` makes the browser wait on the page before it scrolls.
        if state.keeps_hold() {
            let held = state.clone();
            listeners.push(on(
                "touchmove",
                Box::new(move |event| {
                    if held.hold_passed.get() {
                        event.prevent_default();
                    }
                }),
            ));
        }
        listeners
    }

    fn attach(state: &Rc<State>, element: &web_sys::Element) -> Vec<Listener> {
        count_clicks();
        let target: &web_sys::EventTarget = element.as_ref();
        let mut listeners = Vec::new();
        let node = state.node;
        let on = |name: &str, handler: Box<dyn Fn(web_sys::Event)>| {
            listen_on(node, element, name, handler)
        };
        let held = state.clone();
        listeners.push(on(
            "focusin",
            Box::new(move |event| {
                let Some(element) = held.element() else {
                    return;
                };
                let from = event
                    .dyn_ref::<web_sys::FocusEvent>()
                    .and_then(web_sys::FocusEvent::related_target)
                    .and_then(|from| from.dyn_into::<web_sys::Node>().ok());
                if from.is_some_and(|from| element.contains(Some(&from))) {
                    let refocused = event
                        .target()
                        .and_then(|target| target.dyn_into::<web_sys::Node>().ok())
                        .is_some_and(|target| target.is_same_node(Some(&element)));
                    if refocused && held.takes_text() {
                        let sink = held.clone();
                        crate::ime::begin(
                            held.node,
                            held.switches.caret.get(),
                            Rc::new(move |events| sink.ime_events(events)),
                        );
                    }
                    return;
                }
                held.handlers.on_focus_change.call(true);
                if held.takes_text() {
                    let sink = held.clone();
                    crate::ime::begin(
                        held.node,
                        held.switches.caret.get(),
                        Rc::new(move |events| sink.ime_events(events)),
                    );
                    crate::ime::keyboard(held.node, held.switches.keyboard.get());
                }
                beui_reactive::flush();
            }),
        ));
        let held = state.clone();
        listeners.push(on(
            "focusout",
            Box::new(move |event| {
                let Some(element) = held.element() else {
                    return;
                };
                let to = event
                    .dyn_ref::<web_sys::FocusEvent>()
                    .and_then(web_sys::FocusEvent::related_target)
                    .and_then(|to| to.dyn_into::<web_sys::Node>().ok());
                if to.is_some_and(|to| element.contains(Some(&to))) {
                    return;
                }
                crate::ime::end(held.node);
                held.handlers.on_focus_change.call(false);
                beui_reactive::flush();
            }),
        ));
        let held = state.clone();
        listeners.push(on(
            "keydown",
            Box::new(move |event| {
                let Some(event) = event.dyn_ref::<web_sys::KeyboardEvent>() else {
                    return;
                };
                if event.is_composing() {
                    return;
                }
                let Some(key) = beui_web_input::keys::key(event) else {
                    return;
                };
                let modifiers = beui_web_input::keys::modifiers(
                    event.alt_key(),
                    event.ctrl_key(),
                    event.meta_key(),
                    event.shift_key(),
                );
                let mut done = held.handlers.on_key.call(KeyPress {
                    key,
                    pressed: true,
                    repeat: event.repeat(),
                    modifiers,
                });
                let activates = matches!(event.key().as_str(), "Enter" | " ");
                let activating = !held.handlers.on_activate.is_empty()
                    || !held.handlers.on_activate_change.is_empty();
                if !done && activates && activating {
                    if !event.repeat() && !held.activating.replace(true) {
                        held.handlers.on_activate_change.call(true);
                    }
                    done = true;
                }
                let step = match event.key().as_str() {
                    "ArrowRight" | "ArrowUp" => Some(1.0),
                    "ArrowLeft" | "ArrowDown" => Some(-1.0),
                    _ => None,
                };
                if !done
                    && let Some(step) = step
                    && !held.handlers.on_step.is_empty()
                {
                    held.handlers.on_step.call(step);
                    done = true;
                }
                let types = event.key().chars().count() == 1 && !modifiers.command();
                if done && types && held.takes_text() {
                    event.stop_propagation();
                    beui_reactive::flush();
                    return;
                }
                handled(event, done);
            }),
        ));
        let held = state.clone();
        listeners.push(on(
            "keyup",
            Box::new(move |event| {
                let Some(event) = event.dyn_ref::<web_sys::KeyboardEvent>() else {
                    return;
                };
                let Some(key) = beui_web_input::keys::key(event) else {
                    return;
                };
                let modifiers = beui_web_input::keys::modifiers(
                    event.alt_key(),
                    event.ctrl_key(),
                    event.meta_key(),
                    event.shift_key(),
                );
                let mut done = held.handlers.on_key.call(KeyPress {
                    key,
                    pressed: false,
                    repeat: false,
                    modifiers,
                });
                if matches!(event.key().as_str(), "Enter" | " ") && held.activating.replace(false) {
                    held.handlers.on_activate_change.call(false);
                    held.handlers.on_activate.call(());
                    done = true;
                }
                handled(event, done);
            }),
        ));
        let held = state.clone();
        listeners.push(on(
            "pointerdown",
            Box::new(move |event| {
                let (Some(event), Some(element)) =
                    (event.dyn_ref::<web_sys::PointerEvent>(), held.element())
                else {
                    return;
                };
                if !held.hits(&element, event) {
                    return;
                }
                if held.down(&element, event) {
                    event.stop_propagation();
                }
                beui_reactive::flush();
            }),
        ));
        let held = state.clone();
        listeners.push(crate::dom::listen(
            target,
            "pointerdown",
            true,
            move |event: web_sys::Event| {
                let (Some(pointer), Some(element)) =
                    (event.dyn_ref::<web_sys::PointerEvent>(), held.element())
                else {
                    return;
                };
                if !crate::document::contains(held.node) || !held.claims(&element, pointer) {
                    return;
                }
                held.down(&element, pointer);
                event.stop_propagation();
                beui_reactive::flush();
            },
        ));
        if !state.handlers.on_press_outside.is_empty()
            && let Some(document) = crate::dom::document()
        {
            let held = state.clone();
            listeners.push(crate::dom::listen(
                document.as_ref(),
                "pointerdown",
                true,
                move |event: web_sys::Event| {
                    let (Some(pointer), Some(element)) =
                        (event.dyn_ref::<web_sys::PointerEvent>(), held.element())
                    else {
                        return;
                    };
                    if pointer.button() != 0 || !crate::document::contains(held.node) {
                        return;
                    }
                    let inside = event
                        .target()
                        .and_then(|target| target.dyn_into::<web_sys::Node>().ok())
                        .is_some_and(|target| element.contains(Some(&target)));
                    if !inside {
                        let at = placed(
                            &element,
                            pointer.client_x().into(),
                            pointer.client_y().into(),
                        );
                        held.handlers.on_press_outside.call(at.pos);
                        beui_reactive::flush();
                    }
                },
            ));
        }
        let held = state.clone();
        listeners.push(on(
            "pointermove",
            Box::new(move |event| {
                let (Some(event), Some(element)) =
                    (event.dyn_ref::<web_sys::PointerEvent>(), held.element())
                else {
                    return;
                };
                let locked = crate::dom::document()
                    .and_then(|document| document.pointer_lock_element())
                    .is_some_and(|locked| locked == element);
                if locked && !held.handlers.on_motion.is_empty() {
                    held.handlers
                        .on_motion
                        .call(vec2(event.movement_x() as f32, event.movement_y() as f32));
                }
                let samples: Vec<web_sys::PointerEvent> = match held.switches.every_sample.get() {
                    true => crate::dom::call(event.as_ref(), "getCoalescedEvents", &[])
                        .map(|samples| {
                            js_sys::Array::from(&samples)
                                .iter()
                                .filter_map(|sample| sample.dyn_into().ok())
                                .collect()
                        })
                        .filter(|samples: &Vec<web_sys::PointerEvent>| !samples.is_empty())
                        .unwrap_or_else(|| vec![event.clone()]),
                    false => vec![event.clone()],
                };
                if !held.pointed.replace(true) {
                    held.handlers.on_pointed_change.call(true);
                }
                let mut done = false;
                for sample in &samples {
                    done |= held.pointer(sample, PointerStage::Move);
                    let at = press(&element, sample);
                    // A press's own moves go to its owner from the window (`watch_owned`).
                    if held.pressed.get() != Some(event.pointer_id()) {
                        held.handlers.on_hover_move.call(at);
                    }
                }
                handled(event, done);
            }),
        ));
        for (name, stage) in [
            ("pointerup", PointerStage::Up),
            ("pointercancel", PointerStage::Cancel),
        ] {
            let held = state.clone();
            listeners.push(on(
                name,
                Box::new(move |event| {
                    let Some(event) = event.dyn_ref::<web_sys::PointerEvent>() else {
                        return;
                    };
                    let done = held.pointer(event, stage);
                    held.released(event.pointer_id(), stage, true, Some(event));
                    handled(event, done);
                }),
            ));
        }
        for (name, hovered) in [("pointerenter", true), ("pointerleave", false)] {
            let held = state.clone();
            listeners.push(on(
                name,
                Box::new(move |_| {
                    held.handlers.on_hover_change.call(hovered);
                    if !hovered && held.pointed.replace(false) {
                        held.handlers.on_pointed_change.call(false);
                    }
                    beui_reactive::flush();
                }),
            ));
        }
        let held = state.clone();
        listeners.push(on(
            "click",
            Box::new(move |event| {
                let (Some(event), Some(element)) =
                    (event.dyn_ref::<web_sys::MouseEvent>(), held.element())
                else {
                    return;
                };
                if !held.hits(&element, event) {
                    return;
                }
                if after_hold(event) {
                    handled(event, true);
                    return;
                }
                if held.left_to_control(event) {
                    return;
                }
                // The browser's click is the release its owner hears: one it makes for a
                // screen reader comes with no press before it, and is over the node.
                held.owning.set(None);
                if let Some(timer) = held.awaiting.get() {
                    timer.stop();
                }
                if held.swallows_click.replace(false) {
                    handled(event, true);
                    return;
                }
                let owned = held.own(
                    &element,
                    event,
                    PointerButton::Primary,
                    PointerStage::Up,
                    Some(true),
                );
                if owned {
                    event.stop_propagation();
                }
                beui_reactive::flush();
            }),
        ));
        let held = state.clone();
        listeners.push(on(
            "auxclick",
            Box::new(move |event| {
                let (Some(event), Some(element)) =
                    (event.dyn_ref::<web_sys::MouseEvent>(), held.element())
                else {
                    return;
                };
                if event.button() == 1
                    && !held.left_to_control(event)
                    && held.switches.presses.get().middle
                {
                    held.own(
                        &element,
                        event,
                        PointerButton::Middle,
                        PointerStage::Up,
                        Some(true),
                    );
                    handled(event, true);
                }
            }),
        ));
        let held = state.clone();
        listeners.push(on(
            "contextmenu",
            Box::new(move |event| {
                let (Some(event), Some(element)) =
                    (event.dyn_ref::<web_sys::MouseEvent>(), held.element())
                else {
                    return;
                };
                let touch = event
                    .dyn_ref::<web_sys::PointerEvent>()
                    .is_some_and(|event| event.pointer_type() == "touch");
                // A finger's long press is timed (`times_hold`), not taken from here; the
                // browser's own menu stays off such a node.
                if touch && held.times_hold() {
                    handled(event, true);
                    return;
                }
                let secondary = held.switches.presses.get().secondary;
                if !secondary {
                    return;
                }
                let taken = !crate::keys::from_menu_key(event)
                    && held.own(
                        &element,
                        event,
                        PointerButton::Secondary,
                        PointerStage::Down,
                        None,
                    );
                if taken {
                    event.stop_propagation();
                }
                event.prevent_default();
                beui_reactive::flush();
            }),
        ));
        // A node that takes the wheel (`Switches::takes_wheel`) is offered it on its way in,
        // before anything inside it, and again as it bubbles if it and what is inside it left
        // it, as natively.
        for capture in [true, false] {
            if state.handlers.on_wheel.is_empty() {
                break;
            }
            let held = state.clone();
            listeners.push(listen_in_phase(
                node,
                element,
                "wheel",
                capture,
                Box::new(move |event| {
                    // At its own element both listeners hear it: the bubbling one offers it.
                    if capture
                        && (!held.switches.takes_wheel.get()
                            || event.event_phase() == web_sys::Event::AT_TARGET)
                    {
                        return;
                    }
                    let (Some(event), Some(element)) =
                        (event.dyn_ref::<web_sys::WheelEvent>(), held.element())
                    else {
                        return;
                    };
                    let delta = vec2(event.delta_x() as f32, event.delta_y() as f32);
                    let input = beui_web_input::wheel::wheel(
                        delta,
                        event.delta_mode(),
                        event.ctrl_key(),
                        &held.pinch.borrow(),
                    );
                    let at = placed(&element, event.client_x().into(), event.client_y().into());
                    let wheel = match input {
                        Some(Input::Scroll(delta)) => WheelInput::Scroll(ScrollGesture {
                            delta: scrolled(delta, 1.0),
                            fling: Vec2::ZERO,
                            pos: at.pos,
                            local: at.local,
                            size: at.size,
                            modifiers: modifiers(event),
                            held: false,
                            unclaimed: false,
                        }),
                        Some(Input::Zoom(factor)) => WheelInput::Zoom(ZoomGesture {
                            factor,
                            pos: at.pos,
                            local: at.local,
                            size: at.size,
                        }),
                        _ => return,
                    };
                    let done = held.handlers.on_wheel.call(wheel);
                    handled(event, done);
                }),
            ));
        }
        // A focus that types is the nearest taker of plain text, as natively
        // (`beui_core::paste`): the browser types the paste into it, and no listener around it
        // takes it. A listener on its own element still hears it.
        let held = state.clone();
        listeners.push(on(
            "paste",
            Box::new(move |event| {
                if !held.switches.ime.get() || held.handlers.on_text.is_empty() {
                    return;
                }
                let texted = event
                    .dyn_ref::<web_sys::ClipboardEvent>()
                    .and_then(web_sys::ClipboardEvent::clipboard_data)
                    .and_then(|data| data.get_data("text").ok())
                    .is_some_and(|text| !text.is_empty());
                if texted {
                    event.stop_propagation();
                }
            }),
        ));
        listeners
    }

    pub(super) fn decorate(node: NodeId, handlers: Handlers, switches: Rc<Switches>) {
        let state = Rc::new(State {
            node,
            handlers,
            switches,
            pressed: Cell::new(None),
            pointed: Cell::new(false),
            held: Cell::new(None),
            pinch: RefCell::default(),
            composed: RefCell::default(),
            last_press: RefCell::default(),
            clicked: Cell::default(),
            activating: Cell::new(false),
            release: RefCell::default(),
            origin: Cell::new(None),
            holding: RefCell::default(),
            hold_passed: Cell::new(false),
            hold: Cell::new(None),
            owning: Cell::new(None),
            swallows_click: Cell::new(false),
            left: Cell::new(false),
            taken: Cell::new(false),
            settled: Cell::new(false),
            unsettled: Cell::new(None),
            awaiting: Cell::new(None),
            hold_listeners: RefCell::default(),
        });
        let weak = Rc::downgrade(&state);
        state.hold.set(Some(crate::frame::create_timer(move || {
            if let Some(state) = weak.upgrade() {
                state.hold_passes();
            }
            None
        })));
        let weak = Rc::downgrade(&state);
        state.awaiting.set(Some(crate::frame::create_timer(move || {
            if let Some(state) = weak.upgrade() {
                state.swallows_click.set(false);
                state.end_owned();
                beui_reactive::flush();
            }
            None
        })));
        let weak = Rc::downgrade(&state);
        *state.switches.changed.borrow_mut() = Some(Rc::new(move || {
            if let Some(state) = weak.upgrade() {
                state.sync_hold();
            }
        }));
        let attached: RefCell<Option<(web_sys::Element, Vec<Listener>)>> = RefCell::default();
        crate::frame::on_layout(Rc::new(move || {
            let Some(element) = state.element() else {
                return false;
            };
            let mut attached = attached.borrow_mut();
            if attached.as_ref().is_some_and(|(held, _)| *held == element) {
                return false;
            }
            let listeners = attach(&state, &element);
            state.sync_hold();
            let active = crate::dom::document().and_then(|document| document.active_element());
            let holds = attached.is_none()
                && active.is_some_and(|active| element.contains(Some(active.as_ref())));
            *attached = Some((element, listeners));
            drop(attached);
            if holds {
                state.handlers.on_focus_change.call(true);
                if state.takes_text() {
                    let sink = state.clone();
                    crate::ime::begin(
                        state.node,
                        state.switches.caret.get(),
                        Rc::new(move |events| sink.ime_events(events)),
                    );
                    crate::ime::keyboard(state.node, state.switches.keyboard.get());
                }
            }
            holds
        }));
    }
}

pub struct TabStop {
    node: NodeId,
    stop: Cell<bool>,
    yields: bool,
}

impl TabStop {
    pub fn new(node: NodeId, yields: bool) -> Rc<Self> {
        let stop = Rc::new(Self {
            node,
            stop: Cell::new(true),
            yields,
        });
        #[cfg(target_arch = "wasm32")]
        if yields {
            let pass = Rc::clone(&stop);
            crate::frame::on_layout(Rc::new(move || {
                pass.apply();
                false
            }));
        }
        stop
    }

    pub fn set(&self, stop: bool) {
        self.stop.set(stop);
        self.apply();
    }

    fn apply(&self) {
        let inner = self.yields && self.holds_tab_stops();
        let stop = self.stop.get() && !inner;
        crate::document::set_attribute(
            self.node,
            "tabindex",
            Some(if stop { "0" } else { "-1" }.to_owned()),
        );
    }

    #[cfg(target_arch = "wasm32")]
    fn holds_tab_stops(&self) -> bool {
        crate::dom::element(self.node)
            .and_then(|element| {
                element
                    .query_selector(
                        ":is([tabindex], a[href], button, input, select, textarea):not([tabindex=\"-1\"])",
                    )
                    .ok()
                    .flatten()
            })
            .is_some()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn holds_tab_stops(&self) -> bool {
        false
    }
}
