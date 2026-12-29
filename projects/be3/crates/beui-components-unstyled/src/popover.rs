use crate::layer_policy::LayerPolicy;
use crate::presence::use_modal;
use accesskit::{Node, Role};

use crate::anchored::{Anchored, PopupArea, PopupHandle, SheetWhen};
use crate::button::Trigger;
use crate::registered::Placed;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::Placement;

/// What the parts of one `Popover` share, found through context.
#[derive(Clone, Copy)]
pub(crate) struct PopoverRoot {
    open: Binding<bool>,
    /// Whether it is open as a sheet, rather than beside what opened it.
    raised: Signal<bool>,
    label: Memo<String>,
    trigger: NodeRef,
    /// Whether a `Button` that opens it is placed.
    triggered: Placed,
}

impl PopoverRoot {
    pub(crate) fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a `Popover`"))
    }

    pub(crate) fn trigger(&self) -> Trigger {
        let (open, raised) = (self.open, self.raised);
        self.triggered.add();
        Trigger {
            open,
            dropped: create_memo(move || open.get() && !raised.get()),
            node: self.trigger,
        }
    }
}

const PLACEMENT: Placement = Placement::BELOW_START.margin(8);

/// The root of a popover, which lays out nothing itself: among what it builds are a
/// `Button` that `opens` it and, after it, a [`PopoverPopup`] whose face places its content in a
/// [`PopoverContent`]. Without a trigger there is no button: the popup hangs from its `anchor`,
/// something outside the popover, and opens and closes only through `open`.
///
/// `label` names the panel; while `disabled` it is closed.
#[component]
pub fn Popover(
    #[prop(default = ComponentRef::new())] api: ComponentRef<PopoverApi>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] open: Binding<bool>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let disabled = disabled.memo();
    create_effect(move || {
        if disabled.get() {
            untrack(|| open.set(false));
        }
    });
    let root = PopoverRoot {
        open,
        raised: create_signal(false),
        label: label.memo(),
        trigger: NodeRef::new(),
        triggered: Placed::new(),
    };
    api.fill(PopoverApi(root));
    provide_context(root);
    content.call()
}

/// What the [`Popover`] it is placed in opens, as `Anchored` places it beside `anchor` (the
/// trigger without one): its face, built each time it opens (a form that keeps what was typed in
/// it while closed is wrapped in a `Kept`). Its layer traps Tab and gives the focus back on
/// close; content takes focus by binding `focused` to the handle's `open`.
///
/// Its layer passes input through (`LayerPolicy::Pass`): a press outside asks it to close and
/// then lands on what was pressed, except a press on its own trigger, or on the node it hangs
/// from, which is left to that so a second click closes rather than reopens it.
#[component]
pub fn PopoverPopup(
    anchor: Option<Prop<OverlayAnchor>>,
    /// Below what it hangs from and clear of the window's edges, unless given or its `PopupArea`
    /// says otherwise.
    placement: Option<Prop<Placement>>,
    #[prop(default = false)] beak: Prop<bool>,
    #[prop(children)] face: RenderFn<PopupHandle, NodeId>,
) -> DynamicSegment<ListItem> {
    let PopoverRoot {
        open,
        raised,
        trigger,
        triggered,
        ..
    } = PopoverRoot::of("PopoverPopup");
    let anchor = anchor.unwrap_or(Prop::Static(OverlayAnchor::Node(trigger)));
    let held = anchor.clone();
    let placement = placement.unwrap_or_else(|| {
        use_context::<PopupArea>()
            .map_or(Prop::Static(PLACEMENT), |place| place.placement.into_prop())
    });
    let pressed = create_memo(move || match triggered.any() {
        true => Some(trigger),
        false => held.get().node(),
    });
    // Hanging from something outside the popover it stays there, as its button's popup would not.
    let sheet = create_memo(move || match triggered.any() {
        true => SheetWhen::Touched,
        false => SheetWhen::Never,
    });
    view! {
        <Anchored
            anchor
            placement
            beak
            sheet
            policy=LayerPolicy::Pass
            trigger={pressed}
            open
            raised
            face
        />
    }
}

/// What a popover holds, a dialog named by its [`Popover`]'s label.
#[component]
pub fn PopoverContent(children: Child) -> NodeId {
    let label = PopoverRoot::of("PopoverContent").label;
    let modal = use_modal();
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Dialog);
        let label = label.get();
        if !label.is_empty() {
            node.set_label(label);
        }
        if modal.get() {
            node.set_modal();
        }
        node
    }));
    view! {
        <List spacing=0.0>
            <ListItem shrink=1.0>{children}</ListItem>
        </List>
    }
}

#[derive(Clone, Copy)]
pub struct PopoverApi(PopoverRoot);

impl PopoverApi {
    pub fn open(&self) -> bool {
        self.0.open.get_untracked()
    }

    pub fn trigger(&self) -> NodeId {
        self.0.trigger.get()
    }
}
