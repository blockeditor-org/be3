use crate::layer_policy::LayerPolicy;
use crate::layer_stack::{Beak, Overlay};
use crate::sheet::on_sheet_gone;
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
    /// `open`, closing through `close`), or what lies beside the popup's anchor.
    pub sheet: bool,
    pub open: Memo<bool>,
    pub close: Callback<()>,
    /// What a popup given a `beak` points it from, standing off its anchor, once its face binds a
    /// frame to it.
    pub pointer: Beak,
    anchor: Memo<OverlayAnchor>,
}

impl PopupHandle {
    /// A popup beside `anchor`.
    pub(crate) fn beside(
        anchor: Memo<OverlayAnchor>,
        open: Memo<bool>,
        close: Callback<()>,
    ) -> Self {
        Self {
            sheet: false,
            open,
            close,
            pointer: Beak::new(),
            anchor,
        }
    }

    /// `least`, or the width of the node it hangs from where that is wider, in its own units,
    /// once it is laid out (a frame late on the HTML core).
    pub fn width(self, least: f32) -> Memo<f32> {
        let anchor = self.anchor;
        create_memo(move || {
            let node = match anchor.get() {
                OverlayAnchor::Node(node) => node.try_get(),
                _ => None,
            };
            let width = node.and_then(|node| Some(measure(node).get()?.width()));
            width.map_or(least, |width| width.max(least))
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SheetWhen {
    #[default]
    Touched,
    Always,
    Never,
}

/// Where the popups opened inside go, in window coordinates, for a part of the window that must
/// stay in sight: a desktop's bar keeps them on its own display and clear of itself. Provide it as
/// a context; anywhere else they have the whole window.
#[derive(Clone, Copy)]
pub struct PopupArea {
    pub area: Memo<Option<Rect>>,
    /// Which side of what opened them menus and popovers go.
    pub placement: Memo<Placement>,
}

pub(crate) fn popup_area() -> Prop<Option<Rect>> {
    use_context::<PopupArea>().map_or(Prop::Static(None), |place| place.area.into_prop())
}

/// What every popup is: a dropdown placed by `placement` beside `anchor` (or at the point `at`,
/// pinned to the anchor's node) when a mouse or pen opened it, the sheet its face builds when a
/// finger did (`touched_by_finger`), unless `sheet` says otherwise. A dismiss writes `open`
/// false; an `Inert` one (a tooltip) takes no dismissal, so it never claims Back or a press
/// outside. It is built each time it opens and dropped once its close has finished leaving, so
/// a closed one costs nothing; a caller keeps its state while closed by wrapping it in a `Kept`
/// whose `KeepAlive` is outside the popup, as one inside is dropped with it. Bind focus to the
/// handle's `open`, not to its own. `beak` points an arrow at the anchor from the frame the face
/// binds to `PopupHandle::pointer`, as far as the face says.
#[component]
pub fn Anchored(
    anchor: Prop<OverlayAnchor>,
    #[prop(default = None)] at: Prop<Option<Pos2>>,
    #[prop(default = Placement::BELOW_START)] placement: Prop<Placement>,
    #[prop(default = false)] beak: Prop<bool>,
    open: Binding<bool>,
    #[prop(default = SheetWhen::Touched)] sheet: Prop<SheetWhen>,
    #[prop(default = true)] contains_focus: Prop<bool>,
    #[prop(default = LayerPolicy::BlocksAll)] policy: Prop<LayerPolicy>,
    #[prop(default = None)] trigger: Prop<Option<NodeRef>>,
    #[prop(default = NodeRef::new())] overlay: NodeRef,
    /// Told whether it is open as what lies beside its anchor, rather than as a sheet.
    #[prop(default = create_signal(false))]
    dropped: Signal<bool>,
    #[prop(children)] face: RenderFn<PopupHandle, NodeId>,
) -> DynamicSegment<ListItem> {
    let built = create_signal(false);
    build_as_it_opens(open, built);
    view! {
        <Show value={built}>||
            <AnchoredLayer
                anchor={anchor.clone()}
                at
                placement
                beak
                open
                built
                sheet
                contains_focus
                policy
                trigger
                overlay
                dropped
                face
            />
        </Show>
    }
}

/// Sets `built`, which shows an [`AnchoredLayer`], as `open` does; the layer clears it once gone.
pub(crate) fn build_as_it_opens(open: Binding<bool>, built: Signal<bool>) {
    create_effect(move || {
        if open.get() {
            untrack(|| built.set(true));
        }
    });
}

/// An `Anchored` while it is built.
#[component]
pub(crate) fn AnchoredLayer(
    anchor: Prop<OverlayAnchor>,
    at: Prop<Option<Pos2>>,
    placement: Prop<Placement>,
    beak: Prop<bool>,
    open: Binding<bool>,
    built: Signal<bool>,
    sheet: Prop<SheetWhen>,
    contains_focus: Prop<bool>,
    policy: Prop<LayerPolicy>,
    trigger: Prop<Option<NodeRef>>,
    overlay: NodeRef,
    dropped: Signal<bool>,
    face: RenderFn<PopupHandle, NodeId>,
) -> NodeId {
    let gone = Callback::new(move |()| {
        if built.is_alive() && !open.get_untracked() {
            built.set(false);
        }
    });
    let face = RenderFn::new(move |popup: PopupHandle| {
        match popup.sheet {
            true => on_sheet_gone(move || gone.call(())),
            false => on_cleanup(move || gone.call(())),
        }
        face.call(popup)
    });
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
    let lies_beside = create_memo(move || !as_sheet.get() && open.get());
    create_effect(move || {
        let lies_beside = lies_beside.get();
        untrack(|| dropped.set(lies_beside));
    });
    let raised = create_memo(move || as_sheet.get() && open.get());
    let anchor = create_memo(move || at_point(anchor.get(), at.get()));
    let beside = PopupHandle::beside(
        anchor,
        lies_beside,
        Callback::new(move |()| open.set(false)),
    );
    let dropdown = view! {
        <Overlay
            @node_ref=&overlay
            anchor={anchor}
            placement
            bounds={popup_area()}
            policy
            contains_focus
            trigger
            pointer={beside.pointer}
            beak
            open={lies_beside}
            dismissable={dismissable}
            on_dismiss={move |_: Dismiss| beside.close.call(())}
            content={move || face.call(beside)}
        />
    };
    // A popup that never becomes a sheet (a tooltip) is its overlay alone: no `Overlays` around it
    // and no empty `Show` for a sheet it never builds.
    if never_sheet {
        return dropdown;
    }
    view! {
        <Overlays>
            {dropdown}
            <Show value={as_sheet}>|| {
                face.call(PopupHandle { sheet: true, open: raised, ..beside })
            }</Show>
        </Overlays>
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
