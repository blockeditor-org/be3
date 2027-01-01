use crate::contract::{Active, Backend};
use crate::reactive::BuildFn;
use crate::reactive::Callback;
use crate::reactive::NodeId;
use crate::reactive::NodeRef;
use crate::reactive::OverlayAnchor;
use crate::reactive::Prop;
use crate::reactive::component;
use crate::reactive::{
    Get, Memo, ReadSignal, Set, Signal, StoredCell, create_binding, create_memo, create_signal,
    on_cleanup, provide_context, use_context,
};
use crate::types::Color;
use crate::types::InertBelow;
use crate::types::LayerLevel;
use crate::types::Placement;
use crate::types::Rect;
use crate::types::WindowId;
use crate::types::WindowReport;
use crate::types::WindowSpec;

/// A layer over the document: placed against `anchor`, shown while `open`, making inert beneath
/// it what `inert_below` says. A mechanism: it reports what it hears and decides nothing
/// (unstyled's `Overlay` puts the layer policy over it).
#[component]
pub fn Overlay(
    anchor: Prop<OverlayAnchor>,
    #[prop(default = Placement::BELOW_START)] placement: Prop<Placement>,
    #[prop(default = None)] bounds: Prop<Option<Rect>>,
    /// What it makes inert beneath it while open: a mechanism (unstyled's `LayerPolicy` picks
    /// it, with `takes_input`).
    #[prop(default = InertBelow::Everything)]
    inert_below: Prop<InertBelow>,
    /// Whether it takes input itself; false for what only shows (a tooltip, a drag preview).
    #[prop(default = true)]
    takes_input: Prop<bool>,
    /// Given a node in its content, the layer takes no input, and that node's area alone still
    /// shuts presses out, to no effect: the panel of one on its way out.
    #[prop(default = None)]
    shuts_out: Prop<Option<NodeRef>>,
    /// Given nodes in its content, one that takes the pointer where its content is takes it on
    /// them alone: a press between them goes to what is beneath.
    #[prop(default = None)]
    pieces: Prop<Option<Vec<NodeRef>>>,
    #[prop(default = LayerLevel::Normal)] level: Prop<LayerLevel>,
    /// Keeps Tab inside it and makes it a key boundary.
    #[prop(default = true)]
    contains_focus: Prop<bool>,
    /// Which of the document's windows it draws in, else the one it is built in.
    #[prop(default = None)]
    shown_in: Prop<Option<WindowId>>,
    #[prop(default = None)] trigger: Prop<Option<NodeRef>>,
    pointer: Option<NodeRef>,
    #[prop(default = 0.0)] beak: Prop<f32>,
    /// Whether the layer is open, its content built and shown. Built afresh each time it opens
    /// and dropped when it closes.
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
    layer(Layer {
        anchor,
        placement,
        bounds,
        inert_below,
        takes_input,
        shuts_out,
        pieces,
        level,
        contains_focus,
        shown_in,
        trigger,
        pointer,
        beak,
        window: Prop::Static(None),
        on_report: Callback::empty(),
        dims: Prop::Static(true),
        open,
        on_escape,
        on_press_outside,
        on_closed_with_parent,
        content,
    })
}

/// A layer that a host may show as a window of its own: an `Overlay` given `window` (its spec,
/// `None` while it is an overlay in its window). What unstyled's `Window` shows through; it takes
/// the base `Overlay`'s props and means the same by them.
#[component]
pub fn WindowLayer(
    anchor: Prop<OverlayAnchor>,
    #[prop(default = Placement::BELOW_START)] placement: Prop<Placement>,
    #[prop(default = InertBelow::Everything)] inert_below: Prop<InertBelow>,
    #[prop(default = LayerLevel::Normal)] level: Prop<LayerLevel>,
    #[prop(default = true)] contains_focus: Prop<bool>,
    #[prop(default = None)] shown_in: Prop<Option<WindowId>>,
    pointer: Option<NodeRef>,
    #[prop(default = 0.0)] beak: Prop<f32>,
    /// The window of its own a host shows it as, `None` while it is an overlay in its window.
    window: Prop<Option<WindowSpec>>,
    /// Hears what the host reports of that window.
    on_report: Callback<WindowReport>,
    /// Whether the scrim of a `Backdrop` in its content shows (`use_overlay_scrim` reads it
    /// either way).
    #[prop(default = true)]
    dims: Prop<bool>,
    open: Prop<bool>,
    on_escape: Callback<(), bool>,
    on_press_outside: Callback<bool>,
    on_closed_with_parent: Callback<()>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    layer(Layer {
        anchor,
        placement,
        bounds: Prop::Static(None),
        inert_below,
        takes_input: Prop::Static(true),
        shuts_out: Prop::Static(None),
        pieces: Prop::Static(None),
        level,
        contains_focus,
        shown_in,
        trigger: Prop::Static(None),
        pointer,
        beak,
        window,
        on_report,
        dims,
        open,
        on_escape,
        on_press_outside,
        on_closed_with_parent,
        content,
    })
}

struct Layer {
    anchor: Prop<OverlayAnchor>,
    placement: Prop<Placement>,
    bounds: Prop<Option<Rect>>,
    inert_below: Prop<InertBelow>,
    takes_input: Prop<bool>,
    shuts_out: Prop<Option<NodeRef>>,
    pieces: Prop<Option<Vec<NodeRef>>>,
    level: Prop<LayerLevel>,
    contains_focus: Prop<bool>,
    shown_in: Prop<Option<WindowId>>,
    trigger: Prop<Option<NodeRef>>,
    pointer: Option<NodeRef>,
    beak: Prop<f32>,
    window: Prop<Option<WindowSpec>>,
    on_report: Callback<WindowReport>,
    dims: Prop<bool>,
    open: Prop<bool>,
    on_escape: Callback<(), bool>,
    on_press_outside: Callback<bool>,
    on_closed_with_parent: Callback<()>,
    content: BuildFn<NodeId>,
}

fn layer(layer: Layer) -> NodeId {
    let Layer {
        anchor,
        placement,
        bounds,
        inert_below,
        takes_input,
        shuts_out,
        pieces,
        level,
        contains_focus,
        shown_in,
        trigger,
        pointer,
        beak,
        window,
        on_report,
        dims,
        open,
        on_escape,
        on_press_outside,
        on_closed_with_parent,
        content,
    } = layer;
    let open = create_memo(move || open.get());
    let backdrop = OverlayBackdrop {
        color: create_signal(None),
        radius: create_signal(0.0),
        claimed: StoredCell::new(false),
    };
    Active::overlay(OverlayProps {
        anchor,
        placement,
        bounds,
        scrim: Prop::dynamic(move || match dims.get() {
            true => backdrop.color.get(),
            false => None,
        }),
        scrim_radius: Prop::dynamic(move || backdrop.radius.get()),
        inert_below,
        takes_input,
        shuts_out,
        pieces,
        level,
        contains_focus,
        shown_in,
        trigger,
        pointer,
        beak,
        window,
        on_report,
        on_escape,
        on_press_outside,
        on_closed_with_parent,
        open,
        content: BuildFn::new(move || {
            provide_context(backdrop);
            content.call()
        }),
    })
}

/// What a core is handed to build an `Overlay` or a `WindowLayer`: their props, with the scrim a
/// `Backdrop` in the content sets and whether the layer is open as a memo.
pub(crate) struct OverlayProps {
    pub(crate) anchor: Prop<OverlayAnchor>,
    pub(crate) placement: Prop<Placement>,
    pub(crate) bounds: Prop<Option<Rect>>,
    pub(crate) scrim: Prop<Option<Color>>,
    pub(crate) scrim_radius: Prop<f32>,
    pub(crate) inert_below: Prop<InertBelow>,
    pub(crate) takes_input: Prop<bool>,
    pub(crate) shuts_out: Prop<Option<NodeRef>>,
    pub(crate) pieces: Prop<Option<Vec<NodeRef>>>,
    pub(crate) level: Prop<LayerLevel>,
    pub(crate) contains_focus: Prop<bool>,
    pub(crate) shown_in: Prop<Option<WindowId>>,
    pub(crate) trigger: Prop<Option<NodeRef>>,
    pub(crate) pointer: Option<NodeRef>,
    pub(crate) beak: Prop<f32>,
    pub(crate) window: Prop<Option<WindowSpec>>,
    pub(crate) on_report: Callback<WindowReport>,
    pub(crate) on_escape: Callback<(), bool>,
    pub(crate) on_press_outside: Callback<bool>,
    pub(crate) on_closed_with_parent: Callback<()>,
    pub(crate) open: Memo<bool>,
    pub(crate) content: BuildFn<NodeId>,
}

/// Where a `Backdrop` in an overlay's content hands its colour and radius.
#[derive(Clone, Copy)]
struct OverlayBackdrop {
    color: Signal<Option<Color>>,
    radius: Signal<f32>,
    /// Whether a `Backdrop` holds it: an overlay has one scrim.
    claimed: StoredCell<bool>,
}

/// The scrim a `Backdrop` sets on the overlay this is called in the content of, clear while none
/// is placed: for what shows it somewhere else too.
#[derive(Clone, Copy)]
pub struct OverlayScrim {
    pub color: Memo<Color>,
    pub radius: ReadSignal<f32>,
}

pub fn use_overlay_scrim() -> OverlayScrim {
    let OverlayBackdrop { color, radius, .. } =
        use_context().expect("an overlay's scrim is read in its content");
    OverlayScrim {
        color: create_memo(move || color.get().unwrap_or(Color::TRANSPARENT)),
        radius: radius.read_only(),
    }
}

/// The scrim of the overlay it is placed in, around that overlay's content (a dialog's panel):
/// the overlay lays it beneath its content over what it makes inert, the whole window or the
/// node it hangs from, rounded by `radius`. It is a marker, not a subtree of its own: the core
/// keeps the scrim's node, so it covers exactly the blocked region, counts in what the layer
/// covers for presses and embeds, and makes a layer that blocks everything modal to assistive
/// technology. A clear one does all that and paints nothing. The scrim of a layer that escapes its
/// window is its host's to fill (`EscapedLayer::scrim`). One per overlay, directly around its
/// panel: a second in the same overlay panics. It returns its children.
#[component]
pub fn Backdrop(
    color: Prop<Color>,
    #[prop(default = 0.0)] radius: Prop<f32>,
    #[prop(children)] content: crate::reactive::Child,
) -> NodeId {
    let backdrop =
        use_context::<OverlayBackdrop>().expect("a `Backdrop` is placed in an overlay's content");
    assert!(
        !backdrop.claimed.replace(true),
        "an overlay has one `Backdrop`, directly around its panel; this one is its second"
    );
    // Bindings, not effects: the scrim is set as the content is built, in the flush the
    // overlay opens in, and even while a kept subtree holding it is paused.
    create_binding(move || backdrop.color.set(Some(color.get())));
    create_binding(move || backdrop.radius.set(radius.get()));
    on_cleanup(move || {
        if backdrop.claimed.is_alive() {
            backdrop.claimed.set(false);
        }
        if backdrop.color.is_alive() {
            backdrop.color.set(None);
            backdrop.radius.set(0.0);
        }
    });
    content
}
