//! The layer policy, run: which open layer an Escape, a back gesture or a press outside closes.
//! The cores only report what their layers hear (`Overlay`'s `on_escape` and
//! `on_press_outside`, and the document's layer listener) and give facts (`beui::layers`);
//! everything that decides is here, written once for both cores (`layer_policy`).
//!
//! A document gets its stack the first time anything registers with it (`Overlay`, `use_layer`,
//! `on_back`), so every root that uses unstyled's layers has one; a bare core with none
//! dismisses nothing.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use beui_view::layers;
use beui_view::reactive::*;
use beui_view::types::{BackGesture, BackReach, Dismiss, LayerLevel, LayerReport};

use crate::layer_policy::{LayerEvent, LayerFacts, LayerPolicy, Target, targets};
use crate::presence::{OverlayPresence, OverlaysWithin};

/// What a layer's owner tells the stack: how it treats input around it, whether it may be
/// asked to close, and who hears that it should.
#[derive(Clone, Copy)]
pub struct LayerSpec {
    pub open: Memo<bool>,
    pub policy: Memo<LayerPolicy>,
    pub level: Memo<LayerLevel>,
    pub dismissable: Memo<bool>,
    pub on_dismiss: Callback<Dismiss>,
}

struct Registered {
    id: u64,
    /// The overlay node the layer is, once built.
    overlay: NodeRef,
    spec: LayerSpec,
}

struct Handler {
    id: u64,
    at: Option<NodeRef>,
    enabled: Cell<bool>,
    /// Whether it goes a step back within its layer (`steps_back`), so only back reaches it.
    step: bool,
    /// Answers whether the gesture was its own, not the next page's (`goes_back`).
    on_back: Callback<BackGesture, bool>,
}

/// What a dismissal reaches: a `Target` by what it is, not where it was, which another layer
/// closing changes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Aim {
    Handler(u64),
    Layer(NodeId),
}

impl Aim {
    fn at(target: Target, overlays: &[Option<NodeId>]) -> Option<Self> {
        match target {
            Target::Handler(id) => Some(Self::Handler(id)),
            Target::Layer(index) => overlays.get(index).copied().flatten().map(Self::Layer),
        }
    }
}

#[derive(Default)]
struct Inner {
    layers: RefCell<Vec<Rc<Registered>>>,
    handlers: RefCell<Vec<Rc<Handler>>>,
    next: Cell<u64>,
    /// Where a back gesture under way goes, from its start to its end.
    gesture: Cell<Option<Aim>>,
    /// Back given up by what it went to, which had yet to finish going back, and all that came
    /// since: given again once the frame shows what is left.
    waiting: RefCell<VecDeque<BackGesture>>,
    again: Cell<Option<Timer>>,
    /// Whether whether back is taken is to be worked out again after the next input pass.
    refreshing: Cell<bool>,
    /// Whether an open layer shuts out everything beneath it.
    blocks: Cell<Option<Signal<bool>>>,
}

#[derive(Clone)]
struct LayerStack(Rc<Inner>);

fn stack() -> LayerStack {
    tree_local(|| {
        let stack = LayerStack(Rc::default());
        stack.0.blocks.set(Some(create_signal(false)));
        let heard = stack.clone();
        layers::set_layer_listener(Callback::new(move |report| heard.heard(report)));
        // Whether back is taken follows the layers: one opening or closing changes which
        // handlers are shown and which layer they are in, owned by the policy or not.
        let revision = layers::revision();
        let followed = stack.clone();
        create_effect(move || {
            revision.get();
            untrack(|| followed.refresh_now_and_soon());
        });
        let waited = stack.clone();
        let again = create_timer(move || waited.give_waiting().then_some(Duration::ZERO));
        stack.0.again.set(Some(again));
        stack
    })
}

impl LayerStack {
    fn next_id(&self) -> u64 {
        let id = self.0.next.get();
        self.0.next.set(id + 1);
        id
    }

    /// The open layers as the policy reads them, base layer first, with the overlay each
    /// stands for.
    fn facts(&self) -> (Vec<LayerFacts>, Vec<Option<NodeId>>) {
        let open = layers::open_layers();
        let registered = self.0.layers.borrow();
        let mut facts = vec![LayerFacts {
            parent: None,
            policy: LayerPolicy::Pass,
            dismissable: false,
            back_handler: self.handler_in(None, true),
            dismiss_handler: None,
            reach: BackReach::Within,
        }];
        let mut overlays = vec![None];
        for layer in &open {
            let parent = layer
                .parent
                .and_then(|parent| open.iter().position(|other| other.overlay == parent))
                .map_or(0, |index| index + 1);
            let owner = registered
                .iter()
                .find(|registered| registered.overlay.try_get() == Some(layer.overlay));
            // One on its way out only shows still: what is asked goes to what is beneath it.
            let leaving = owner.is_some_and(|owner| !owner.spec.open.get_untracked());
            let (policy, dismissable) = match owner {
                Some(_) if leaving => (LayerPolicy::Pass, false),
                Some(owner) => {
                    let spec = owner.spec;
                    (
                        spec.policy.get_untracked(),
                        spec.dismissable.get_untracked() && !spec.on_dismiss.is_empty(),
                    )
                }
                // A layer no policy owns (a tooltip, a drag preview, a window) closes on
                // nothing, and shuts out what its mechanisms say.
                None => (LayerPolicy::of(layer.inert_below, layer.takes_input), false),
            };
            let handler_in = |steps| match leaving {
                true => None,
                false => self.handler_in(Some(layer.overlay), steps),
            };
            facts.push(LayerFacts {
                parent: Some(parent),
                policy,
                dismissable,
                back_handler: handler_in(true),
                dismiss_handler: handler_in(false),
                reach: layer.reach,
            });
            overlays.push(Some(layer.overlay));
        }
        (facts, overlays)
    }

    /// The latest enabled back handler shown in `layer` (the document's own content at `None`),
    /// with `steps` those that go a step back within it too.
    fn handler_in(&self, layer: Option<NodeId>, steps: bool) -> Option<u64> {
        let handlers = self.0.handlers.borrow();
        handlers
            .iter()
            .rev()
            .filter(|handler| handler.enabled.get() && (steps || !handler.step))
            .find(|handler| match handler.at.and_then(|at| at.try_get()) {
                Some(node) => layers::node_shown(node) && layers::layer_containing(node) == layer,
                None => handler.at.is_none() && layer.is_none(),
            })
            .map(|handler| handler.id)
    }

    fn deliver(&self, aim: Aim, reason: Dismiss) {
        match aim {
            Aim::Handler(id) => {
                let on_back = self.on_back(id);
                if let Some(on_back) = on_back {
                    let _ = on_back.call(BackGesture::Invoked);
                }
            }
            // One closed since it was aimed at has nothing left to close.
            Aim::Layer(overlay) => {
                let owner = self.owner_of(overlay);
                if let Some(owner) = owner.filter(|owner| owner.spec.open.get_untracked()) {
                    owner.spec.on_dismiss.call(reason);
                }
            }
        }
    }

    fn on_back(&self, id: u64) -> Option<Callback<BackGesture, bool>> {
        let handlers = self.0.handlers.borrow();
        handlers
            .iter()
            .find(|handler| handler.id == id)
            .map(|handler| handler.on_back)
    }

    fn owner_of(&self, overlay: NodeId) -> Option<Rc<Registered>> {
        let layers = self.0.layers.borrow();
        layers
            .iter()
            .find(|registered| registered.overlay.try_get() == Some(overlay))
            .cloned()
    }

    /// Runs `event`, delivering each target `reason`; whether anything heard it.
    fn run(&self, event: LayerEvent, reason: Dismiss) -> bool {
        let (facts, overlays) = self.facts();
        let found = targets(&event, &facts);
        for aim in found
            .iter()
            .filter_map(|target| Aim::at(*target, &overlays))
        {
            self.deliver(aim, reason);
        }
        self.refresh();
        !found.is_empty()
    }

    fn index_of(overlays: &[Option<NodeId>], overlay: NodeId) -> Option<usize> {
        overlays.iter().position(|held| *held == Some(overlay))
    }

    /// Where Escape starts with the focus where it is now.
    fn escape_from(&self, facts: &[LayerFacts], overlays: &[Option<NodeId>]) -> usize {
        let held = focused_node().and_then(layers::layer_containing);
        match held.and_then(|layer| Self::index_of(overlays, layer)) {
            Some(index) => index,
            // With the focus in no layer (still on what opened one, say), Escape starts from the
            // topmost layer the policy owns that could take it: one that may close, or a modal
            // one, which keeps it from what is beneath. A layer that only passes input around it
            // and never closes (a toast stack, a floating panel, a dock's revealed band) is
            // passed over.
            None => (1..facts.len())
                .rev()
                .find(|index| {
                    let layer = facts[*index];
                    let takes_escape = match layer.policy {
                        LayerPolicy::Inert => false,
                        LayerPolicy::Pass => layer.dismissable,
                        LayerPolicy::BlocksParent | LayerPolicy::BlocksAll => true,
                    };
                    takes_escape
                        && overlays[*index]
                            .and_then(|overlay| self.owner_of(overlay))
                            .is_some()
                })
                .unwrap_or(0),
        }
    }

    fn escape_in(&self, overlay: NodeId) -> bool {
        let (_, overlays) = self.facts();
        match Self::index_of(&overlays, overlay) {
            Some(from) => self.run(LayerEvent::Escape { from }, Dismiss::Escape),
            None => false,
        }
    }

    fn pressed_outside(&self, overlay: NodeId, on_trigger: bool) {
        // A press on the layer's own trigger is left to it, so it toggles the layer.
        if on_trigger {
            return;
        }
        let (_, overlays) = self.facts();
        if let Some(layer) = Self::index_of(&overlays, overlay) {
            self.run(
                LayerEvent::PressOutside {
                    layers: vec![layer],
                },
                Dismiss::OutsidePress,
            );
        }
    }

    fn asked(&self, overlay: NodeId, reason: Dismiss) {
        let (_, overlays) = self.facts();
        if let Some(layer) = Self::index_of(&overlays, overlay) {
            self.run(LayerEvent::Asked { layer }, reason);
        }
    }

    /// What the document's layers hear as a whole.
    fn heard(&self, report: LayerReport) -> bool {
        match report {
            LayerReport::Escape => {
                let (facts, overlays) = self.facts();
                let from = self.escape_from(&facts, &overlays);
                self.run(LayerEvent::Escape { from }, Dismiss::Escape)
            }
            LayerReport::Back(gesture) => {
                self.back(gesture);
                true
            }
        }
    }

    fn back(&self, gesture: BackGesture) {
        if !self.0.waiting.borrow().is_empty() {
            self.0.waiting.borrow_mut().push_back(gesture);
        } else if !self.give(gesture) {
            self.0.waiting.borrow_mut().push_back(gesture);
            if let Some(again) = self.0.again.get() {
                again.start(Duration::ZERO);
            }
        }
    }

    /// Gives back what waited. Whether some waits again.
    fn give_waiting(&self) -> bool {
        loop {
            let Some(gesture) = self.0.waiting.borrow().front().copied() else {
                return false;
            };
            if !self.give(gesture) {
                return true;
            }
            self.0.waiting.borrow_mut().pop_front();
        }
    }

    /// Gives `gesture` to what takes it. Whether that kept it.
    fn give(&self, gesture: BackGesture) -> bool {
        let (facts, overlays) = self.facts();
        let under_way = self.0.gesture.get();
        let aim = match (gesture, under_way) {
            (BackGesture::Started { .. }, _) | (_, None) => targets(&LayerEvent::Back, &facts)
                .first()
                .and_then(|target| Aim::at(*target, &overlays)),
            (_, Some(aim)) => Some(aim),
        };
        // One that never heard its gesture end would stay where it was taken.
        if let (BackGesture::Started { .. }, Some(Aim::Handler(id))) = (gesture, under_way)
            && let Some(on_back) = self.on_back(id)
        {
            let _ = on_back.call(BackGesture::Cancelled);
        }
        self.0.gesture.set(match gesture {
            BackGesture::Started { .. } => aim,
            BackGesture::Progressed(_) => self.0.gesture.get(),
            BackGesture::Cancelled | BackGesture::Invoked => None,
        });
        let mut kept = true;
        match aim {
            Some(Aim::Handler(id)) => {
                if let Some(on_back) = self.on_back(id) {
                    kept = on_back.call(match gesture {
                        BackGesture::Progressed(progress) => {
                            BackGesture::Progressed(progress.clamp(0.0, 1.0))
                        }
                        gesture => gesture,
                    });
                }
            }
            Some(aim @ Aim::Layer(_)) if gesture == BackGesture::Invoked => {
                self.deliver(aim, Dismiss::Back);
            }
            _ => {}
        }
        if !kept {
            self.0.gesture.set(None);
        }
        self.refresh();
        kept
    }

    /// Tells the document whether back is taken now, and again once the frame's input has run:
    /// a handler's or a layer's node is filled as it is built, after what registered it.
    fn refresh_now_and_soon(&self) {
        self.refresh();
        if !self.0.refreshing.replace(true) {
            let stack = self.clone();
            after_input(move || {
                stack.0.refreshing.set(false);
                stack.refresh();
            });
        }
    }

    /// Tells the document whether back is taken now.
    fn refresh(&self) {
        let (facts, _) = self.facts();
        layers::set_wants_back(!targets(&LayerEvent::Back, &facts).is_empty());
        if let Some(blocks) = self.0.blocks.get() {
            let mut open = facts.iter().skip(1);
            blocks.set(open.any(|layer| layer.policy == LayerPolicy::BlocksAll));
        }
    }
}

/// What a layer's owner hands its `Overlay` (or `Window`) so the policy hears what it reports,
/// once it knows the node (`bind`).
#[derive(Clone, Copy)]
pub struct LayerReports {
    pub on_escape: Callback<(), bool>,
    pub on_press_outside: Callback<bool>,
    pub on_closed_with_parent: Callback<()>,
}

/// Registers a layer with the document's policy for as long as the calling scope lives:
/// `overlay` is the `@node_ref` of the `Overlay` or `Window` the reports go to.
pub fn use_layer(spec: LayerSpec, overlay: NodeRef) -> LayerReports {
    let stack = stack();
    let registered = Rc::new(Registered {
        id: stack.next_id(),
        overlay,
        spec,
    });
    stack.0.layers.borrow_mut().push(Rc::clone(&registered));
    let held = Rc::downgrade(&registered);
    let escaped = stack.clone();
    let on_escape = Callback::new(move |()| {
        held.upgrade()
            .and_then(|registered| registered.overlay.try_get())
            .is_some_and(|overlay| escaped.escape_in(overlay))
    });
    let held = Rc::downgrade(&registered);
    let pressed = stack.clone();
    let on_press_outside = Callback::new(move |on_trigger: bool| {
        if let Some(overlay) = held
            .upgrade()
            .and_then(|registered| registered.overlay.try_get())
        {
            pressed.pressed_outside(overlay, on_trigger);
        }
    });
    let on_closed_with_parent = Callback::new(move |()| spec.on_dismiss.call(Dismiss::WithParent));
    // Whether back is taken follows the layer opening, gone and changing its policy or level
    // through the layers' revision (`stack`); whether it may close, and is on its way out, are the
    // policy's own.
    let watched = stack.clone();
    create_effect(move || {
        spec.dismissable.get();
        spec.open.get();
        untrack(|| watched.refresh_now_and_soon());
    });
    let id = registered.id;
    let removed = stack.clone();
    on_cleanup(move || {
        removed
            .0
            .layers
            .borrow_mut()
            .retain(|registered| registered.id != id);
        removed.refresh();
    });
    LayerReports {
        on_escape,
        on_press_outside,
        on_closed_with_parent,
    }
}

/// Hears back while `enabled`: a gesture's start, its progress and its end, or `Invoked` alone.
/// Within the layer it sits in, the latest enabled handler hears back, Escape, a press outside
/// and an ask to close before the layer itself, so all of them play the same slide-away. In a
/// component it belongs to the component's node, and counts only while that is shown; outside
/// one, to the document's own content. A component whose root is an overlay (a `Dialog`) sits in
/// the layer beneath it, so one inside the overlay is what goes a step back in it.
pub fn on_back<M1>(
    enabled: impl beui_view::reactive::IntoPropValue<Prop<bool>, M1>,
    handler: impl Fn(BackGesture) + 'static,
) {
    listen(enabled.into_prop_value(), false, move |gesture| {
        handler(gesture);
        true
    });
}

/// `steps_back` for what follows the gesture and takes a while to go back. `handler` answers whether
/// the gesture was its own. One it ends its going back for instead is the next page's, and is given
/// again, with all that follows it, to whatever takes back once that page shows.
pub(crate) fn goes_back(enabled: Prop<bool>, handler: impl Fn(BackGesture) -> bool + 'static) {
    listen(enabled, true, handler);
}

/// `on_back` for a layer's own surface, which follows the gesture: what dismisses the layer is the
/// layer's to hear, with its reason.
pub(crate) fn follows_back(enabled: Prop<bool>, handler: impl Fn(BackGesture) + 'static) {
    listen(enabled, true, move |gesture| {
        handler(gesture);
        true
    });
}

/// Goes a step back within the layer on back while `enabled`, as a back button does, which says
/// so with this: a styled `BackButton` for itself. Escape, a press outside and an ask to close pass
/// it by and close the layer.
pub fn steps_back<M1>(
    enabled: impl beui_view::reactive::IntoPropValue<Prop<bool>, M1>,
    step: Callback<()>,
) {
    listen(enabled.into_prop_value(), true, move |gesture| {
        if gesture == BackGesture::Invoked {
            step.call(());
        }
        true
    });
}

fn listen(enabled: Prop<bool>, step: bool, handler: impl Fn(BackGesture) -> bool + 'static) {
    let stack = stack();
    let at = try_current_component().map(|_| component_node());
    let handler = Rc::new(Handler {
        id: stack.next_id(),
        at,
        enabled: Cell::new(enabled.get_untracked()),
        step,
        on_back: Callback::new(handler),
    });
    stack.0.handlers.borrow_mut().push(Rc::clone(&handler));
    let watched = stack.clone();
    let held = Rc::clone(&handler);
    // Made in kept-alive content, it counts only while that content is shown, which a kept
    // subtree says itself: no layer changes as a collapsed `Disclosure` opens again.
    let kept = kept_shown();
    create_effect(move || {
        if let Some(kept) = kept {
            kept.get();
        }
        let enabled = enabled.get();
        held.enabled.set(enabled);
        untrack(|| {
            if !enabled && watched.0.gesture.get() == Some(Aim::Handler(held.id)) {
                watched.0.gesture.set(None);
            }
            watched.refresh_now_and_soon();
        });
    });
    let id = handler.id;
    on_cleanup(move || {
        stack
            .0
            .handlers
            .borrow_mut()
            .retain(|handler| handler.id != id);
        if stack.0.gesture.get() == Some(Aim::Handler(id)) {
            stack.0.gesture.set(None);
        }
        stack.refresh();
    });
}

/// Asks the layer `overlay` to close for `reason`, as the policy would on a press outside it:
/// its back handler hears it first, and a layer that may not close stays.
pub fn dismiss_layer(overlay: NodeId, reason: Dismiss) {
    stack().asked(overlay, reason);
}

/// Whether a layer open in this document (a menu, a dialog, a sheet), not on its way out, shuts out
/// everything beneath it: back is its own to hear, whatever is embedded beneath goes back too.
pub fn layer_blocks() -> ReadSignal<bool> {
    let blocks = stack().0.blocks.get();
    blocks.expect("the stack was made with it").read_only()
}

/// What an overlay's beak points from, for the face that draws it to say.
#[derive(Clone, Copy)]
pub struct Beak {
    frame: NodeRef,
    reach: Signal<f32>,
}

impl Beak {
    pub fn new() -> Self {
        Self {
            frame: NodeRef::new(),
            reach: create_signal(0.0),
        }
    }

    /// The reference to bind to the frame it points from, whose edge it reaches `reach` past to
    /// what it points at.
    pub fn frame(self, reach: f32) -> NodeRef {
        self.reach.set(reach);
        self.frame
    }

    /// How far it reaches while it `points`.
    pub(crate) fn reach(self, points: bool) -> f32 {
        match points {
            true => self.reach.get(),
            false => 0.0,
        }
    }

    pub(crate) fn node(self) -> NodeRef {
        self.frame
    }
}

impl Default for Beak {
    fn default() -> Self {
        Self::new()
    }
}

/// The base `Overlay` with the layer policy deciding its dismissal: Escape with the focus in it, back,
/// and a press outside it (not on its `trigger`) reach `on_dismiss` as the policy says
/// (projects/be3/guides/beui/overlays.md, Dismissing). Without `on_dismiss`, or with `dismissable` false, it
/// closes on none of them. A layer closed because its parent closed hears
/// `Dismiss::WithParent`. It stays shown while what its content registers lingers
/// (`OverlayPresence::linger_while`), `Inert` from the moment it closes. It provides that presence
/// and whether it is modal to its content, and counts in the `OverlaysWithin` around it unless
/// `Inert`. Every other prop is the base `Overlay`'s.
#[component]
pub fn Overlay(
    anchor: Prop<OverlayAnchor>,
    #[prop(default = beui_view::types::Placement::BELOW_START)] placement: Prop<
        beui_view::types::Placement,
    >,
    #[prop(default = None)] bounds: Prop<Option<beui_view::types::Rect>>,
    #[prop(default = LayerPolicy::BlocksAll)] policy: Prop<LayerPolicy>,
    #[prop(default = None)] pieces: Prop<Option<Vec<NodeRef>>>,
    #[prop(default = LayerLevel::Normal)] level: Prop<LayerLevel>,
    #[prop(default = true)] contains_focus: Prop<bool>,
    #[prop(default = None)] shown_in: Prop<Option<beui_view::types::WindowId>>,
    #[prop(default = None)] trigger: Prop<Option<NodeRef>>,
    pointer: Option<Beak>,
    /// Whether `pointer` points at the anchor.
    #[prop(default = false)]
    beak: Prop<bool>,
    open: Prop<bool>,
    #[prop(default = true)] dismissable: Prop<bool>,
    on_dismiss: Callback<Dismiss>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    let open = open.memo();
    let policy = policy.memo();
    let level = level.memo();
    let dismissable = dismissable.memo();
    let presence = OverlayPresence::new(
        open,
        create_memo(move || policy.get() == LayerPolicy::BlocksAll),
    );
    if let Some(within) = use_context::<OverlaysWithin>() {
        within.follow(create_memo(move || {
            open.get() && policy.get().takes_input()
        }));
    }
    let shown = presence.shown();
    create_effect(move || {
        if !shown.get() {
            untrack(|| presence.prune());
        }
    });
    // On its way out only its panel shuts presses out, so one beside it goes to what it lands on.
    let leaving = presence.leaving();
    let held = NodeRef::new();
    let reports = use_layer(
        LayerSpec {
            open,
            policy,
            level,
            dismissable,
            on_dismiss,
        },
        held,
    );
    view! {
        <beui_view::components::overlay::Overlay
            @node_ref=&held
            anchor={anchor}
            placement={placement}
            bounds={bounds}
            inert_below={move || policy.get().inert_below()}
            takes_input={move || policy.get().takes_input()}
            shuts_out={leaving}
            pieces
            level={level}
            contains_focus={contains_focus}
            shown_in={shown_in}
            trigger={trigger}
            pointer={pointer.map(Beak::node)}
            beak={move || pointer.map_or(0.0, |pointer| pointer.reach(beak.get()))}
            open={shown}
            on_escape={reports.on_escape}
            on_press_outside={reports.on_press_outside}
            on_closed_with_parent={reports.on_closed_with_parent}
            content={move || {
                presence.provide();
                content.call()
            }}
        />
    }
}

/// The layer Escape would close now, with the focus where it is: what a listener that hears
/// Escape before the layers (an embedded program's keys) asks before handing it on.
pub fn escape_layer() -> Option<NodeId> {
    let stack = stack();
    let (facts, overlays) = stack.facts();
    let from = stack.escape_from(&facts, &overlays);
    match targets(&LayerEvent::Escape { from }, &facts).first() {
        Some(Target::Layer(index)) => overlays.get(*index).copied().flatten(),
        Some(Target::Handler(_)) => overlays.get(from).copied().flatten(),
        None => None,
    }
}
