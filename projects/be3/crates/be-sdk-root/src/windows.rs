//! Routing each window's raw input over the layers the root drew last.

use std::cell::Cell;
use std::rc::Rc;

use be_lib_geometry::Pos2;
use be_lib_input_router::{Drag, Pointer, Routed, Router};
use be_lib_layers::{Layer, LayerId, LayerList, PressAreas, PressedLayers, Surface, WindowLayers};
use be_lib_stable_hash::HashMap;
use be_lib_ui_types::input::{Input, KeyChord, Modifiers, PointerButton, Timed};

/// What the router delivers to one surface: `input`, its positions in the surface's own pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Delivery {
    pub target: LayerId,
    pub surface: Surface,
    pub input: Input,
    /// When the input it came of was sampled (`Timed::time`); none for what the router made
    /// itself, such as a focus moving.
    pub time: Option<u64>,
    /// The modifier keys held as it was routed, which say which of the chords the root
    /// intercepted a key it hears was (its palette's, F6 or Shift+F6).
    pub modifiers: Modifiers,
    /// Another surface the pointer is over while a press made on this one holds it: another
    /// screen of the same app (`timed-input.over`), as be-host tells an app, so a tab dragged
    /// out of one of an app's windows is over another; or another program window, which a
    /// program's drag reaches (`host-input.over`). With where the pointer is in its pixels, as
    /// the input's position is in this one's.
    pub over: Option<(Surface, Pos2)>,
}

/// What a carry between surfaces (`Windows::start_drag`) does over one layer: the router's
/// `Drag`, its points in the layer's surface's pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Dragged {
    pub target: LayerId,
    pub surface: Surface,
    pub drag: Drag,
    /// The modifier keys held as it did, which say what a drop does.
    pub modifiers: Modifiers,
}

/// One window's routing: its router, and the layers it routes by.
struct Window {
    window: Option<u64>,
    router: Router<LayerId>,
    layers: PressedLayers,
    /// The last list drawn left it out: it went, and is forgotten once nothing holds it.
    gone: bool,
    /// The layer whose pointer lock the window's input took away (the platform released it,
    /// or the focus moved), which is not granted it again until it stops asking for it, so a
    /// lock the user let go of is not taken back at once from a request not yet withdrawn.
    unlocked: Option<LayerId>,
    /// The layers beneath the one capturing presses that had the keyboard as it came, or were to
    /// be given it since, the latest last: the last one drawn gets it once it may
    /// (`Windows::settle_focus`).
    behind: Vec<LayerId>,
    /// The one of `behind` it was last moved to (`Windows::focus`).
    promised: Option<LayerId>,
    /// Whether it went where something asked since `Windows::take_moved`.
    moved: bool,
    /// The layer that captured presses when the focus was last settled.
    capturing: Option<LayerId>,
    /// One opened over the others since `Windows::take_covered`.
    covered: bool,
}

impl Window {
    /// The layer beneath the one capturing presses that has the keyboard, until the focus is
    /// settled, or gets it once that one goes.
    fn beneath(&self) -> Option<LayerId> {
        let drawn = |id: &LayerId| self.layers.layer(*id).is_some();
        let focused = self.router.focused();
        focused
            .filter(|focused| !self.layers.keyable(*focused))
            .or_else(|| self.behind.iter().rev().copied().find(drawn))
    }

    /// Keeps the keyboard out of the layers beneath the one that captures presses, which takes
    /// it, and gives it to the last of those once nothing captures over it. What those held as
    /// it came ends.
    fn settle_focus(&mut self) -> Vec<Routed<LayerId>> {
        let focused = self.router.focused();
        let capturing = self.layers.capturing().map(|layer| layer.id);
        let mut routed = Vec::new();
        if std::mem::replace(&mut self.capturing, capturing) != capturing && capturing.is_some() {
            self.covered = true;
            routed = self.router.let_go(|holder| self.layers.keyable(holder));
        }
        if focused.is_some_and(|focused| self.layers.keyable(focused)) {
            if capturing.is_none() {
                self.behind.clear();
                self.promised = None;
            }
            return routed;
        }
        if let Some(focused) = focused {
            self.keep_behind(focused);
        }
        let back = self
            .behind
            .iter()
            .rposition(|layer| self.layers.keyable(*layer));
        let next = back.map(|at| self.behind.remove(at)).or(capturing);
        self.moved |= next.is_some() && next == self.promised;
        if capturing.is_none() {
            self.behind.clear();
            self.promised = None;
        }
        routed.extend(self.router.focus(next));
        routed
    }

    /// Has `layer` get the keyboard once it may.
    fn keep_behind(&mut self, layer: LayerId) {
        self.behind.retain(|held| *held != layer);
        self.behind.push(layer);
    }
}

/// A router per window over the layers drawn last.
///
/// Input for a window is never dropped, even one the last list leaves out, since a release
/// dropped would leave its press held: a window the root never drew routes against no layers,
/// and one that went routes against the layers it had last until every press on it lifts. Then
/// its router goes, and the surface it had focused hears it lost the focus.
pub struct Windows {
    compositor: LayerId,
    /// The chords every window's router hands `compositor` ahead of the focus.
    intercepted: Vec<KeyChord>,
    /// Shared by the windows' routers, as the keyboard may go from a view of one to another's.
    by_key: Rc<Cell<Option<bool>>>,
    windows: Vec<Window>,
    /// What carries between surfaces did since the last `take_dragged`, in order.
    dragged: Vec<Dragged>,
    /// The last of those taken.
    held: Option<Dragged>,
}

impl Windows {
    /// Routes intercepted keys and system gestures to `compositor`.
    pub fn new(compositor: LayerId) -> Self {
        Self {
            compositor,
            intercepted: Vec::new(),
            by_key: Rc::default(),
            windows: Vec::new(),
            dragged: Vec::new(),
            held: None,
        }
    }

    /// The layer intercepted chords and system gestures go to.
    pub(crate) fn compositor(&self) -> LayerId {
        self.compositor
    }

    /// Hands `chords` to the compositor in every window from now on, ahead of the layer focused
    /// there, in place of those it took before: a key pressed with one of them goes to the
    /// compositor, and so does its release. A dialog takes Escape this way while it is open.
    pub fn intercept(&mut self, chords: Vec<KeyChord>) {
        for routing in &mut self.windows {
            routing.router.intercept(chords.clone());
        }
        self.intercepted = chords;
    }

    /// Moves the keyboard in `window` to `target`, or takes it from every layer there. Answers
    /// what that tells the layer that had it and the one that gets it. A layer the window was not
    /// drawn with last cannot take it, so the keyboard goes to no layer. While a layer captures
    /// presses (a dialog, the lock screen), one beneath it gets the keyboard only once that layer
    /// goes, and none takes it from it.
    pub fn focus(&mut self, window: Option<u64>, target: Option<LayerId>) -> Vec<Delivery> {
        self.give(window, target, true)
    }

    /// Gives the keyboard in `window` back to `target`, which had it before what now went took it:
    /// as `focus`, but nothing asked for it (`take_moved`).
    pub(crate) fn give_back(&mut self, window: Option<u64>, target: LayerId) -> Vec<Delivery> {
        self.give(window, Some(target), false)
    }

    fn give(&mut self, window: Option<u64>, target: Option<LayerId>, asked: bool) -> Vec<Delivery> {
        let at = self.at(window);
        let routing = &mut self.windows[at];
        // A layer that went while the focus was elsewhere cannot take it: it goes nowhere.
        let target = target.filter(|target| routing.layers.layer(*target).is_some());
        let routed = match target {
            Some(target) if !routing.layers.keyable(target) => {
                // What had it as the capturing layer came goes behind first.
                let routed = routing.settle_focus();
                routing.keep_behind(target);
                if asked {
                    routing.promised = Some(target);
                }
                routed
            }
            None if routing.layers.capturing().is_some() => routing.settle_focus(),
            target => routing.router.focus(target),
        };
        let modifiers = routing.router.modifiers();
        let (deliveries, dragged) = delivered(&routing.layers, routed, None, modifiers);
        self.dragged.extend(dragged);
        deliveries
    }

    /// Moves the keyboard in `window` to `target`, which asked for it as it opened (`focus`,
    /// `take_moved`).
    pub(crate) fn hand(&mut self, window: Option<u64>, target: LayerId) -> Vec<Delivery> {
        let told = self.focus(window, Some(target));
        let at = self.at(window);
        let routing = &mut self.windows[at];
        routing.moved |= routing.router.focused() == Some(target);
        told
    }

    /// Whether the keyboard in `window` went where something asked it to go since the last call:
    /// a layer it was handed to (`hand`), or one it was moved to beneath another that captured
    /// presses, which went.
    pub(crate) fn take_moved(&mut self, window: Option<u64>) -> bool {
        self.windows
            .iter_mut()
            .find(|routing| routing.window == window)
            .is_some_and(|routing| std::mem::take(&mut routing.moved))
    }

    /// The root made its surface `surface` anew, so what shows it now heard nothing of its layer's
    /// input: a press held on it holds nothing, and it is told of the keyboard if it has it.
    pub(crate) fn remade(&mut self, surface: u32) -> Vec<Delivery> {
        let mut deliveries = Vec::new();
        for routing in &mut self.windows {
            let mut layers = routing.layers.layers.iter();
            let Some(layer) = layers.find(|layer| layer.surface == Surface::Root(surface)) else {
                continue;
            };
            let layer = layer.id;
            let focused = routing.router.focused() == Some(layer);
            routing.router.went(layer);
            if focused {
                let routed = routing.router.focus(Some(layer));
                let modifiers = routing.router.modifiers();
                let (told, dragged) = delivered(&routing.layers, routed, None, modifiers);
                deliveries.extend(told);
                self.dragged.extend(dragged);
            }
        }
        deliveries
    }

    /// Tells the layers drawn last what a mouse that rests is over, where they came, went or moved
    /// under it, those in `shut` that it is over none of them (`Router::rest`).
    pub(crate) fn rest(&mut self, shut: &[LayerId]) -> Vec<Delivery> {
        let mut deliveries = Vec::new();
        for routing in &mut self.windows {
            let routed = routing.router.rest(&routing.layers, shut);
            let modifiers = routing.router.modifiers();
            let (told, dragged) = delivered(&routing.layers, routed, None, modifiers);
            deliveries.extend(told);
            self.dragged.extend(dragged);
        }
        deliveries
    }

    /// The layers `shut` in `window` did not hear what `route` answered for them.
    pub(crate) fn unheard(&mut self, window: Option<u64>, shut: &[LayerId]) {
        let at = self.at(window);
        for layer in shut {
            self.windows[at].router.unheard(*layer);
        }
    }

    /// Has the layer that captures presses in each window hold the keyboard, and gives it back to
    /// the layer beneath that had it, or was to be given it meanwhile, once it no longer does:
    /// after the layers drawn last changed (`drew`), and what follows of that has moved it.
    /// Answers what that tells the layers it moved between.
    pub(crate) fn settle_focus(&mut self) -> Vec<Delivery> {
        let mut deliveries = Vec::new();
        for routing in &mut self.windows {
            let routed = routing.settle_focus();
            let modifiers = routing.router.modifiers();
            let (told, dragged) = delivered(&routing.layers, routed, None, modifiers);
            deliveries.extend(told);
            self.dragged.extend(dragged);
        }
        deliveries
    }

    /// The layer that has the keyboard in `window` as `layer` would take it: the focused one, or
    /// while `layer` is beneath one that captures presses, the one that gets the keyboard once
    /// it goes.
    pub(crate) fn keyed_with(&self, window: Option<u64>, layer: LayerId) -> Option<LayerId> {
        let routing = self.routing(window)?;
        match routing.layers.keyable(layer) || routing.layers.capturing().is_none() {
            true => routing.router.focused(),
            false => routing.beneath(),
        }
    }

    /// The layer that has the keyboard in `window` among the apps and what the root shows with
    /// them: the focused one, or while a surface of the root's own captures presses over them (a
    /// dialog, the lock screen), the one that gets it once that goes.
    pub fn keyed(&self, window: Option<u64>) -> Option<LayerId> {
        let routing = self.routing(window)?;
        match self.own_capturing(window) {
            Some(_) => routing.beneath(),
            None => routing.router.focused(),
        }
    }

    /// The surface of the root's own that captures presses over everything in `window` (a dialog,
    /// the lock screen), if one does.
    pub fn own_capturing(&self, window: Option<u64>) -> Option<&Layer> {
        let capturing = self.routing(window)?.layers.capturing();
        capturing.filter(|layer| matches!(layer.surface, Surface::Root(_)))
    }

    /// Whether a layer that captures presses came over the others in `window` since the last
    /// call: what those held ended.
    pub(crate) fn take_covered(&mut self, window: Option<u64>) -> bool {
        self.windows
            .iter_mut()
            .find(|routing| routing.window == window)
            .is_some_and(|routing| std::mem::take(&mut routing.covered))
    }

    /// Whether `layer` is reached in `window`: none beneath a layer that captures presses is
    /// (`WindowLayers::keyable`).
    pub(crate) fn keyable(&self, window: Option<u64>, layer: LayerId) -> bool {
        self.routing(window)
            .is_some_and(|routing| routing.layers.keyable(layer))
    }

    /// The window whose layers drawn last hold the layer `layer`.
    pub fn window_of(&self, layer: LayerId) -> Option<Option<u64>> {
        self.windows
            .iter()
            .find(|routing| routing.layers.layer(layer).is_some())
            .map(|routing| routing.window)
    }

    /// Whether `window` has a router.
    pub fn routes(&self, window: Option<u64>) -> bool {
        self.windows.iter().any(|routing| routing.window == window)
    }

    /// The layer focused in `window`, as it was drawn last: the one keys go to.
    pub fn focused(&self, window: Option<u64>) -> Option<&Layer> {
        let routing = self.routing(window)?;
        routing.layers.layer(routing.router.focused()?)
    }

    /// The layer `layer` in `window`, as it was drawn last.
    pub fn layer(&self, window: Option<u64>, layer: LayerId) -> Option<&Layer> {
        self.routing(window)?.layers.layer(layer)
    }

    /// The layer under the pointer in `window`, as it was drawn last: the one whose cursor
    /// shape the window shows.
    pub fn hovered(&self, window: Option<u64>) -> Option<&Layer> {
        let routing = self.routing(window)?;
        routing.layers.layer(routing.router.hovered()?)
    }

    /// Starts carrying something from the layer showing `surface`, whose press `pointer` holds, in
    /// whichever window it is held (be-lib-input-router's `start_drag`): its press ends
    /// cancelled, and from then on the layer under the pointer hears the carry, until the release
    /// drops it there or Escape puts it down (`take_dragged`). Nothing when no layer showing it
    /// holds a press of `pointer`. Answers what the layer that held the press hears.
    pub fn start_drag(&mut self, surface: Surface, pointer: Pointer) -> Option<Vec<Delivery>> {
        for routing in &mut self.windows {
            let Some(from) = routing.router.held(pointer) else {
                continue;
            };
            if routing
                .layers
                .layer(from)
                .is_none_or(|layer| layer.surface != surface)
            {
                continue;
            }
            let routed = routing.router.start_drag(&routing.layers, pointer);
            let modifiers = routing.router.modifiers();
            let (deliveries, dragged) = delivered(&routing.layers, routed, None, modifiers);
            self.dragged.extend(dragged);
            return Some(deliveries);
        }
        None
    }

    /// Carries something over `window` from outside it, where the mouse is there
    /// (be-lib-input-router's `carry_in`), until `drop_in` or `put_down` (`take_dragged`).
    pub fn carry_in(&mut self, window: Option<u64>) {
        self.carry_with(window, |routing| routing.router.carry_in(&routing.layers));
    }

    /// Lets go of what is carried over `window` from outside it, where the mouse is there.
    pub fn drop_in(&mut self, window: Option<u64>) {
        self.carry_with(window, |routing| {
            routing.router.drop_carried(&routing.layers)
        });
    }

    fn carry_with(
        &mut self,
        window: Option<u64>,
        carry: impl FnOnce(&mut Window) -> Vec<Routed<LayerId>>,
    ) {
        let mut windows = self.windows.iter_mut();
        if let Some(routing) = windows.find(|routing| routing.window == window) {
            let routed = carry(routing);
            let modifiers = routing.router.modifiers();
            let (_, dragged) = delivered(&routing.layers, routed, None, modifiers);
            self.dragged.extend(dragged);
        }
    }

    /// The layer showing `surface`, in whichever window.
    pub fn showing(&self, surface: Surface) -> Option<&Layer> {
        self.windows
            .iter()
            .flat_map(|routing| &routing.layers.layers)
            .find(|layer| layer.surface == surface)
    }

    /// Hands the press `pointer` holds in `window` to the layer `to` (`Router::hand_down`): a child its
    /// placer promoted during it. Answers what the layer that held it hears: it cancelled.
    pub fn hand_down(
        &mut self,
        window: Option<u64>,
        pointer: be_lib_input_router::Pointer,
        to: LayerId,
    ) -> Vec<Delivery> {
        let Some(routing) = self
            .windows
            .iter_mut()
            .find(|routing| routing.window == window)
        else {
            return Vec::new();
        };
        let Some(from) = routing.router.held(pointer) else {
            return Vec::new();
        };
        let routed = routing.router.hand_down(from, to);
        let modifiers = routing.router.modifiers();
        let (deliveries, dragged) = delivered(&routing.layers, routed, None, modifiers);
        self.dragged.extend(dragged);
        deliveries
    }

    /// Hands the press the layer `from` holds to `to`, one it is placed in (`Router::hand_over`): a
    /// program window moved by it there. Answers what each hears; nothing while it holds none.
    pub fn hand_over(&mut self, from: LayerId, to: LayerId) -> Vec<Delivery> {
        let mut deliveries = Vec::new();
        for routing in &mut self.windows {
            let routed = routing.router.hand_over(&routing.layers, from, to);
            let modifiers = routing.router.modifiers();
            let (told, dragged) = delivered(&routing.layers, routed, None, modifiers);
            self.dragged.extend(dragged);
            deliveries.extend(told);
        }
        deliveries
    }

    /// Whether a window carries something between surfaces (`start_drag`), until it is dropped
    /// or put down.
    pub fn carrying(&self) -> bool {
        self.windows.iter().any(|routing| routing.router.carrying())
    }

    /// Where the pointer that carries something between surfaces is, in its window's points.
    pub fn carried_at(&self) -> Option<be_lib_geometry::Pos2> {
        self.windows
            .iter()
            .find_map(|routing| routing.router.carried_at())
    }

    /// Puts down what is carried between surfaces, over nothing (`take_dragged`).
    pub fn put_down(&mut self) {
        for routing in &mut self.windows {
            let routed = routing.router.put_down();
            let modifiers = routing.router.modifiers();
            let (_, dragged) = delivered(&routing.layers, routed, None, modifiers);
            self.dragged.extend(dragged);
        }
    }

    /// What carries between surfaces did since the last call, in order.
    pub fn take_dragged(&mut self) -> Vec<Dragged> {
        let dragged = std::mem::take(&mut self.dragged);
        if let Some(last) = dragged.last() {
            self.held = Some(last.clone());
        }
        dragged
    }

    /// Has `take_dragged` hand over again where what is carried is held.
    pub fn hear_held(&mut self) {
        let held = self.held.as_ref();
        let held = held.filter(|held| self.carrying() && matches!(held.drag, Drag::Over(_)));
        self.dragged.extend(held.cloned());
    }

    /// The layer in `window` holding the pointer lock, which only the focused one may.
    pub fn locked(&self, window: Option<u64>) -> Option<&Layer> {
        let routing = self.routing(window)?;
        routing.layers.layer(routing.router.locked()?)
    }

    /// Grants the pointer lock in each window to its focused layer if `wants` says it asks for
    /// it, and releases it from a layer that no longer asks or lost the focus. A layer whose
    /// lock the window's input took away (the platform released it) is granted it again only
    /// once it stopped asking and asks anew. A layer that stops asking let go of it itself, so
    /// it hears nothing: it may have asked again since.
    pub fn lock(&mut self, wants: impl Fn(&Layer) -> bool) {
        for routing in &mut self.windows {
            if let Some(unlocked) = routing.unlocked
                && !routing.layers.layer(unlocked).is_some_and(&wants)
            {
                routing.unlocked = None;
            }
            let asking = routing.router.focused().filter(|focused| {
                routing.unlocked != Some(*focused)
                    && routing.layers.layer(*focused).is_some_and(&wants)
            });
            if routing.router.locked().is_some() && routing.router.locked() != asking {
                routing.router.unlock();
            }
            if let Some(asking) = asking {
                routing.router.lock(asking);
            }
        }
    }

    /// Takes the pointer in `window` back from the layer with the keyboard, with whatever else it
    /// was given (`Embedding::hand_intercepted`). Answers what that tells it.
    pub fn take_back(&mut self, window: Option<u64>) -> Vec<Delivery> {
        let at = self.at(window);
        let routing = &mut self.windows[at];
        let mut released = routing.router.unlock();
        if released.is_empty() {
            released.extend(routing.router.focused().map(|target| Routed::Input {
                target,
                input: Input::PointerUnlocked,
            }));
        }
        let modifiers = routing.router.modifiers();
        delivered(&routing.layers, released, None, modifiers).0
    }

    /// The layer a primary mouse press at `at` in `window` would reach now, as its router would route
    /// it, changing nothing (`Router::reaches`): the one a press already holds, a placer
    /// claiming it with the modifiers held, or the one under it, among the layers drawn last.
    /// What drive's `hit` asks.
    pub fn reaches(&self, window: Option<u64>, at: be_lib_geometry::Pos2) -> Option<LayerId> {
        let routing = self.routing(window)?;
        let (mouse, button) = (be_lib_input_router::Pointer::Mouse, PointerButton::Primary);
        routing.router.reaches(&routing.layers, mouse, button, at)
    }

    /// The layers `window` was drawn with last, bottom first: none for a window never drawn.
    pub fn layers(&self, window: Option<u64>) -> &[Layer] {
        self.routing(window)
            .map_or(&[], |routing| &routing.layers.layers)
    }

    fn routing(&self, window: Option<u64>) -> Option<&Window> {
        self.windows.iter().find(|routing| routing.window == window)
    }

    /// Takes `list` as the layers drawn last. A window it leaves out has gone: its router goes
    /// once nothing is pressed on it. A layer a window's list leaves out is forgotten: the
    /// focus, a lock or a key it held go to no layer, and a press it held holds none until it
    /// lifts. Answers what that tells the surfaces those windows
    /// focused.
    pub fn drew(&mut self, list: LayerList) -> Vec<Delivery> {
        for routing in &mut self.windows {
            routing.gone = true;
        }
        for layers in list.windows {
            let window = layers.window.map(|window| window.raw());
            let router = self.router();
            match self
                .windows
                .iter_mut()
                .find(|routing| routing.window == window)
            {
                Some(routing) => {
                    // A layer the list leaves out went: the router forgets it, so the focus,
                    // the pointer lock and the keys it held go nowhere, rather than to whatever
                    // later takes its id without hearing it had them, and a press it held holds
                    // no layer until it lifts. It hears nothing of it, as it is gone.
                    for layer in &routing.layers.layers {
                        if layers.layer(layer.id).is_none() {
                            routing.router.went(layer.id);
                        }
                    }
                    routing.layers.window = layers;
                    routing.gone = false;
                }
                None => self.windows.push(Window {
                    window,
                    router,
                    layers: PressedLayers {
                        window: layers,
                        areas: HashMap::default(),
                    },
                    gone: false,
                    unlocked: None,
                    behind: Vec::new(),
                    promised: None,
                    moved: false,
                    capturing: None,
                    covered: false,
                }),
            }
        }
        self.prune()
    }

    /// Has each layer drawn last take a press as `areas` says the surface it shows does.
    pub(crate) fn take_presses(&mut self, areas: impl Fn(&Layer) -> Option<PressAreas>) {
        for routing in &mut self.windows {
            let layers = routing.layers.window.layers.iter();
            routing.layers.areas = layers
                .filter_map(|layer| Some((layer.id, areas(layer)?)))
                .collect();
        }
    }

    /// Routes `window`'s `events` by its layers, and answers each delivery with the surface it
    /// is for and the time of the event it came of.
    pub fn route(&mut self, window: Option<u64>, events: Vec<Timed>) -> Vec<Delivery> {
        let at = self.at(window);
        let routing = &mut self.windows[at];
        let mut deliveries = Vec::new();
        for Timed { input, time } in events {
            let locked = routing.router.locked();
            let finger = match &input {
                Input::Touch { id, .. } => Some(Pointer::Touch(*id)),
                _ => None,
            };
            // The layers a press holds the pointer, the pen or the finger for as it came, its
            // release among them: what they hear over another screen of their app says so
            // (`over`).
            let holding: Vec<LayerId> = [Pointer::Mouse, Pointer::Pen]
                .into_iter()
                .chain(finger)
                .filter_map(|pointer| routing.router.held(pointer))
                .collect();
            let mut routed = routing.router.route(&routing.layers, input);
            routed.extend(routing.settle_focus());
            if locked.is_some() && routing.router.locked().is_none() {
                routing.unlocked = locked;
            }
            let modifiers = routing.router.modifiers();
            let (mut delivered, dragged) = delivered(&routing.layers, routed, time, modifiers);
            for delivery in delivered
                .iter_mut()
                .filter(|delivery| holding.contains(&delivery.target))
            {
                delivery.over = over(&routing.layers, delivery.target, &delivery.input);
            }
            deliveries.extend(delivered);
            self.dragged.extend(dragged);
        }
        deliveries.extend(self.prune());
        deliveries
    }

    /// The modifiers held in `window`.
    pub(crate) fn modifiers(&self, window: Option<u64>) -> Modifiers {
        let routing = self.routing(window);
        routing.map_or(Modifiers::NONE, |routing| routing.router.modifiers())
    }

    /// Where `window`'s routing is, made for it if it has none: one never drawn routes against
    /// no layers, and is forgotten once nothing holds it.
    fn at(&mut self, window: Option<u64>) -> usize {
        if let Some(at) = self
            .windows
            .iter()
            .position(|routing| routing.window == window)
        {
            return at;
        }
        let router = self.router();
        self.windows.push(Window {
            window,
            router,
            layers: PressedLayers::default(),
            gone: true,
            unlocked: None,
            behind: Vec::new(),
            promised: None,
            moved: false,
            capturing: None,
            covered: false,
        });
        self.windows.len() - 1
    }

    /// A new window's router, which hands the compositor the chords it intercepts.
    fn router(&self) -> Router<LayerId> {
        let mut router = Router::new(self.compositor);
        router.intercept(self.intercepted.clone());
        router.share_by_key(&self.by_key);
        router
    }

    /// Forgets the windows that went and hold no press, and answers the focus each lost.
    fn prune(&mut self) -> Vec<Delivery> {
        let mut lost = Vec::new();
        self.windows.retain(|routing| {
            let keep = !routing.gone || routing.router.holding();
            if !keep
                && let Some(target) = routing.router.focused()
                && let Some(layer) = routing
                    .layers
                    .layers
                    .iter()
                    .find(|layer| layer.id == target)
            {
                lost.push(Delivery {
                    target,
                    surface: layer.surface,
                    input: Input::Focus(false),
                    time: None,
                    modifiers: routing.router.modifiers(),
                    over: None,
                });
            }
            keep
        });
        lost
    }
}

/// What `routed` delivers to the layers of `layers`, each at `time`, and what the carry it
/// routed did over them, with the `modifiers` held.
fn delivered(
    layers: &WindowLayers,
    routed: Vec<Routed<LayerId>>,
    time: Option<u64>,
    modifiers: Modifiers,
) -> (Vec<Delivery>, Vec<Dragged>) {
    let mut deliveries = Vec::new();
    let mut dragged = Vec::new();
    for routed in routed {
        match routed {
            Routed::Input { target, input } => {
                if let Some(layer) = layers.layer(target) {
                    deliveries.push(Delivery {
                        target,
                        surface: layer.surface,
                        input,
                        time,
                        modifiers,
                        over: None,
                    });
                }
            }
            Routed::Drag { target, drag } => {
                if let Some(layer) = layers.layer(target) {
                    dragged.push(Dragged {
                        target,
                        surface: layer.surface,
                        drag,
                        modifiers,
                    });
                }
            }
        }
    }
    (deliveries, dragged)
}

#[cfg(test)]
mod tests;

/// For `input`, a pointer's or a pen's the router sent `target` while a press made on it holds
/// it, with its position in `target`'s pixels: another surface of its kind the position is
/// over, and where in its pixels. For a screen, another screen of the same app, the nearest among
/// the layer under it and its placers (as be-host's desktop `aim` finds it): a tab dragged over
/// another app's editor in one of its app's windows is over that window. For a program window,
/// another program window under it, which a drag the program began (a Wayland data-device drag)
/// enters.
fn over(layers: &WindowLayers, target: LayerId, input: &Input) -> Option<(Surface, Pos2)> {
    let layer = layers.layer(target)?;
    let mine = |under: Surface| match (layer.surface, under) {
        (
            Surface::Screen { instance, surface },
            Surface::Screen {
                instance: other,
                surface: shown,
            },
        ) => other == instance && shown != surface,
        (Surface::Host(window), Surface::Host(other)) => other != window,
        _ => false,
    };
    if !matches!(layer.surface, Surface::Screen { .. } | Surface::Host(_)) {
        return None;
    }
    let at = match input {
        Input::PointerMoved(at)
        | Input::PointerButton { pos: at, .. }
        | Input::Pen { pos: at, .. }
        | Input::Touch { pos: at, .. } => at,
        _ => return None,
    };
    let window = layer.transform.apply(*at);
    let under = layers
        .placers(layers.topmost(window)?)
        .find(|under| under.surface == layer.surface || mine(under.surface))?;
    if under.surface == layer.surface {
        return None;
    }
    Some((under.surface, under.local(window)?))
}
