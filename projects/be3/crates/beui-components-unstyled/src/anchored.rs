use crate::layer_policy::LayerPolicy;
use crate::layer_stack::Overlay;
use beui_view::measure::measure;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::Dismiss;
use beui_view::types::Placement;
use beui_view::types::{Pos2, Rect, Vec2};

/// What an anchored popup tells its face, which it calls once for each form it opens in.
#[derive(Clone, Copy)]
pub struct PopupHandle {
    /// Whether this form is a sheet, which the face builds itself (a `ModalSheet` open while
    /// `shown`, closing through `close`), or what lies beside the popup's anchor.
    pub sheet: bool,
    pub shown: Memo<bool>,
    pub close: Callback<()>,
    /// The frame a popup given a `beak` stands off its anchor and points the beak from, once
    /// its face binds one to it.
    pub pointer: NodeRef,
    anchor: Memo<OverlayAnchor>,
}

impl PopupHandle {
    /// A popup beside `anchor`.
    pub(crate) fn beside(
        anchor: Memo<OverlayAnchor>,
        shown: Memo<bool>,
        close: Callback<()>,
    ) -> Self {
        Self {
            sheet: false,
            shown,
            close,
            pointer: NodeRef::new(),
            anchor,
        }
    }

    /// `least`, or the width of the node it hangs from where that is wider, in its own units,
    /// once it is laid out (a frame late on the HTML core).
    pub fn width(self, least: f32) -> Memo<f32> {
        let anchor = self.anchor;
        create_memo(move || {
            let node = match anchor.get() {
                OverlayAnchor::Node(node) | OverlayAnchor::Band { node, .. } => node.try_get(),
                _ => None,
            };
            let width = node.and_then(|node| Some(measure(node).get()?.size.x));
            width.map_or(least, |width| width.max(least))
        })
    }
}

/// What a composite with one popup of its own (a select, a date field) hands that popup's face:
/// the popup, and what it holds.
#[derive(Clone, Copy)]
pub struct PopupContent {
    pub popup: PopupHandle,
    /// Builds the content, each time the popup opens.
    pub content: BuildFn<NodeId>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SheetWhen {
    #[default]
    Touched,
    Always,
    Never,
}

/// What every popup is: a dropdown placed by `placement` beside `anchor` (or at the point `at`,
/// pinned to the anchor's node) when a mouse or pen opened it, the sheet its face builds when a
/// finger did (`touched_by_finger`), unless `sheet` says otherwise. A dismiss writes `open`
/// false; an `Inert` one (a tooltip) takes no dismissal, so it never claims Back or a press
/// outside. The dropdown's face is built each time it opens and removed once it has closed, and
/// the sheet's stays from the first time one opens (what its `ModalSheet` holds comes and goes),
/// so a caller keeps its state while closed by wrapping it in a `Kept`; bind focus to the
/// handle's `shown`, not to `open`. `beak` points an arrow at the anchor from the frame the face
/// binds to `PopupHandle::pointer`.
#[component]
pub fn Anchored(
    anchor: Prop<OverlayAnchor>,
    #[prop(default = None)] at: Prop<Option<Pos2>>,
    #[prop(default = Placement::BELOW_START)] placement: Prop<Placement>,
    #[prop(default = None)] bounds: Prop<Option<Rect>>,
    #[prop(default = 0.0)] beak: Prop<f32>,
    open: Binding<bool>,
    #[prop(default = SheetWhen::Touched)] sheet: Prop<SheetWhen>,
    #[prop(default = true)] contains_focus: Prop<bool>,
    #[prop(default = LayerPolicy::BlocksAll)] policy: Prop<LayerPolicy>,
    #[prop(default = None)] trigger: Prop<Option<NodeRef>>,
    #[prop(default = NodeRef::new())] overlay: NodeRef,
    #[prop(children)] face: RenderFn<PopupHandle, NodeId>,
) -> NodeId {
    let never_sheet = matches!(sheet, Prop::Static(SheetWhen::Never));
    let inert = policy;
    let dismissable = create_memo(move || inert.get() != LayerPolicy::Inert);
    let mut was_open = false;
    let mut touched = false;
    let as_sheet = create_memo(move || {
        let now = open.get();
        if now && !was_open {
            touched = untrack(touched_by_finger);
        }
        was_open = now;
        match sheet.get() {
            SheetWhen::Touched => touched,
            SheetWhen::Always => true,
            SheetWhen::Never => false,
        }
    });
    let dropped = create_memo(move || !as_sheet.get() && open.get());
    let raised = create_memo(move || as_sheet.get() && open.get());
    let mut ever_raised = false;
    let sheet_built = create_memo(move || {
        ever_raised |= raised.get();
        ever_raised
    });
    let anchor = create_memo(move || at_point(anchor.get(), at.get()));
    let beside = PopupHandle::beside(anchor, dropped, Callback::new(move |()| open.set(false)));
    let dropdown = view! {
        <Overlay
            @node_ref=&overlay
            anchor={anchor}
            placement
            bounds
            policy
            contains_focus
            trigger
            pointer={beside.pointer}
            beak
            open={dropped}
            dismissable={dismissable}
            on_dismiss={move |_: Dismiss| beside.close.call(())}
            content={move || face.call(beside)}
        />
    };
    // A popup that never becomes a sheet (a tooltip) is its overlay alone: no list around it
    // and no empty `Show` for a sheet it never builds.
    if never_sheet {
        return dropdown;
    }
    view! {
        <List spacing=0.0>
            {dropdown}
            <Show value={sheet_built}>|| {
                face.call(PopupHandle { sheet: true, shown: raised, ..beside })
            }</Show>
        </List>
    }
}

/// `anchor`, or the point `at` pinned to its node so it follows the node as it moves.
fn at_point(anchor: OverlayAnchor, at: Option<Pos2>) -> OverlayAnchor {
    let Some(at) = at else {
        return anchor;
    };
    match anchor.node() {
        Some(node) => OverlayAnchor::Pinned {
            node,
            rect: Rect::from_min_size(at, Vec2::ZERO),
        },
        None => OverlayAnchor::Point(at),
    }
}
