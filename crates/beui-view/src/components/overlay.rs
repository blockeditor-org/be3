use crate::reactive::BuildFn;
use crate::reactive::Callback;
use crate::reactive::NodeId;
use crate::reactive::NodeRef;
use crate::reactive::OverlayAnchor;
use crate::reactive::Prop;
use crate::reactive::component;
use crate::reactive::{
    Get, Memo, Set, Signal, StoredCell, create_effect, create_memo, create_signal, on_cleanup,
    provide_context, untrack, use_context,
};
use crate::types::Color;
use crate::types::LayerLevel;
use crate::types::InertBelow;
use crate::types::Placement;
use crate::types::Rect;
use crate::types::WindowId;
use crate::types::WindowSpec;

#[component]
pub fn Overlay(
    anchor: Prop<OverlayAnchor>,
    #[prop(default = Placement::BELOW_START)] placement: Prop<Placement>,
    #[prop(default = None)] bounds: Prop<Option<Rect>>,
    #[prop(default = Color::TRANSPARENT)] scrim: Prop<Color>,
    #[prop(default = 0.0)] scrim_radius: Prop<f32>,
    /// What it makes inert beneath it while open: a mechanism (unstyled's `LayerPolicy` picks
    /// it, with `takes_input`).
    #[prop(default = InertBelow::Everything)]
    inert_below: Prop<InertBelow>,
    /// Whether it takes input itself; false for what only shows (a tooltip, a drag preview).
    #[prop(default = true)]
    takes_input: Prop<bool>,
    #[prop(default = LayerLevel::Normal)] level: Prop<LayerLevel>,
    /// Keeps Tab inside it and makes it a key boundary.
    #[prop(default = true)]
    contains_focus: Prop<bool>,
    #[prop(default = None)] shown_in: Prop<Option<WindowId>>,
    #[prop(default = None)] trigger: Prop<Option<NodeRef>>,
    pointer: Option<NodeRef>,
    #[prop(default = 0.0)] beak: Prop<f32>,
    #[prop(default = None)] window: Prop<Option<WindowSpec>>,
    open: Prop<bool>,
    /// Hears Escape pressed while the focus is in this layer, and says whether it took it. A
    /// report: the core decides nothing, the component owning the layer does.
    on_escape: Callback<(), bool>,
    /// Hears a press that fell outside this layer, with whether it fell on its `trigger`.
    on_press_outside: Callback<bool>,
    /// Hears that the layer closed because the layer it hangs from closed.
    on_closed_with_parent: Callback<()>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    let open = create_memo(move || open.get());
    if let Some(within) = use_context::<OverlaysWithin>() {
        within.follow(create_memo(move || open.get() && takes_input.get()));
    }
    let presence = OverlayPresence::new(
        open,
        create_memo(move || takes_input.get() && inert_below.get() == InertBelow::Everything),
    );
    crate::core::overlay(
        anchor,
        placement,
        bounds,
        scrim,
        scrim_radius,
        inert_below,
        takes_input,
        level,
        contains_focus,
        shown_in,
        trigger,
        pointer,
        beak,
        window,
        on_escape,
        on_press_outside,
        on_closed_with_parent,
        presence,
        content,
    )
}

/// Hears whether any overlay opened beneath where it is provided is open, other than an
/// `Inert` one (a tooltip): whatever provides it can then stay put while a menu or popover opened
/// from inside it is up, as a dock's hidden band stays out while a bar in it has one open. One
/// made inside another's reach counts as one open overlay in it while any of its own is open, so
/// the outer one hears everything beneath it however they nest.
#[derive(Clone, Copy)]
pub struct OverlaysWithin(Signal<usize>);

impl OverlaysWithin {
    pub fn new() -> Self {
        let within = Self(create_signal(0));
        if let Some(outer) = use_context::<Self>() {
            outer.follow(create_memo(move || within.any()));
        }
        within
    }

    /// Whether one is open, tracked.
    pub fn any(self) -> bool {
        self.0.get() > 0
    }

    fn follow(self, open: Memo<bool>) {
        let counted = StoredCell::new(false);
        let count = move |open: bool| {
            if counted.replace(open) != open && self.0.is_alive() {
                self.0.update(|count| match open {
                    true => *count += 1,
                    false => *count = count.saturating_sub(1),
                });
            }
        };
        create_effect(move || {
            let open = open.get();
            untrack(|| count(open));
        });
        on_cleanup(move || count(false));
    }
}

impl Default for OverlaysWithin {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
pub struct OverlayPresence {
    open: Memo<bool>,
    modal: Memo<bool>,
    lingering: Signal<Vec<Memo<bool>>>,
}

impl OverlayPresence {
    pub(crate) fn new(open: Memo<bool>, modal: Memo<bool>) -> Self {
        Self {
            open,
            modal,
            lingering: create_signal(Vec::new()),
        }
    }

    pub(crate) fn modality(self) -> Modality {
        Modality(self.modal)
    }

    pub(crate) fn lingering(self) -> Signal<Vec<Memo<bool>>> {
        self.lingering
    }

    pub(crate) fn shown(self) -> Memo<bool> {
        create_memo(move || {
            self.open.get()
                || self
                    .lingering
                    .with(|lingering| lingering.iter().any(Get::get))
        })
    }

    pub fn open(self) -> Memo<bool> {
        self.open
    }

    /// Provides this presence, and whether it is modal, to the overlay's content; a `Kept` in
    /// the content reads it as the rest of the content does.
    pub(crate) fn provide(self) {
        provide_context(self);
        provide_context(self.modality());
    }

    pub fn linger_while(self, showing: Memo<bool>) {
        self.lingering.update(|lingering| lingering.push(showing));
    }
}

pub fn use_overlay_presence() -> Option<OverlayPresence> {
    use_context::<OverlayPresence>()
}

#[derive(Clone, Copy)]
pub struct Modality(pub Memo<bool>);

pub fn use_modal() -> Memo<bool> {
    let held = use_context::<Modality>();
    create_memo(move || held.is_some_and(|Modality(modal)| modal.get()))
}
