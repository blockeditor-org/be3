use crate::reactive::BuildFn;
use crate::reactive::Callback;
use crate::reactive::NodeId;
use crate::reactive::NodeRef;
use crate::reactive::OverlayAnchor;
use crate::reactive::Prop;
use crate::reactive::component;
use crate::reactive::{Get, create_memo};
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
    let open = create_memo(move || open.get());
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
        open,
        content,
    )
}

