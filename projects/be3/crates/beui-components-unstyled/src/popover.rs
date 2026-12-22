use crate::layer_policy::LayerPolicy;
use crate::presence::use_modal;
use accesskit::{HasPopup, Node, Role};
use beui_view::types::icons::Glyph;

use crate::anchored::{Anchored, PopupHandle, SheetWhen};
use crate::popup_trigger::{PopupTrigger, PopupTriggerHandle};
use crate::registered::Registered;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::Placement;
use beui_view::types::{Pos2, Rect};

/// What the parts of one `Popover` share, found through context.
#[derive(Clone, Copy)]
struct PopoverRoot {
    open: Binding<bool>,
    at: Binding<Option<Pos2>>,
    label: Memo<String>,
    disabled: Memo<bool>,
    trigger: NodeRef,
    /// Whether a [`PopoverTrigger`] is placed.
    triggered: Registered<()>,
}

impl PopoverRoot {
    fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a `Popover`"))
    }
}

/// The root of a popover, which lays out nothing itself: among what it builds are a
/// [`PopoverTrigger`] and, after it, a [`PopoverPopup`] whose face places its content in a
/// [`PopoverPanel`]. Without a trigger there is no button: the popup hangs from its `anchor`,
/// something outside the popover, and opens and closes only through `open`.
///
/// Opened `at` a point, the popup lies there instead, on the node it hangs from. `label` names
/// the trigger and the panel; while `disabled` it is closed.
#[component]
pub fn Popover(
    #[prop(default = ComponentRef::new())] api: ComponentRef<PopoverApi>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] open: Binding<bool>,
    #[prop(default = None)] at: Binding<Option<Pos2>>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let disabled = create_memo(move || disabled.get());
    create_effect(move || {
        if disabled.get() {
            untrack(|| open.set(false));
        }
    });
    let root = PopoverRoot {
        open,
        at,
        label: create_memo(move || label.get()),
        disabled,
        trigger: NodeRef::new(),
        triggered: Registered::new(),
    };
    api.fill(PopoverApi(root));
    provide_context(root);
    content.call()
}

/// The button of the [`Popover`] it is placed in: a press opens and closes it.
#[component]
pub fn PopoverTrigger(
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = false)] icon_only: Prop<bool>,
    #[prop(children)] content: Render<PopupTriggerHandle, NodeId>,
) -> NodeId {
    let PopoverRoot {
        open,
        label,
        disabled,
        trigger,
        triggered,
        ..
    } = PopoverRoot::of("PopoverTrigger");
    triggered.add(());
    view! {
        <PopupTrigger
            @node_ref=&trigger
            open
            popup=HasPopup::Dialog
            label={label}
            glyph
            icon_only
            disabled={disabled}
            content
        />
    }
}

/// What the [`Popover`] it is placed in opens, as `Anchored` places it beside `anchor` (the
/// trigger without one): its face, built each time it opens (a form that keeps what was typed in
/// it while closed is wrapped in a `Kept`). Its layer traps Tab and gives the focus back on
/// close; content takes focus by binding `focused` to the handle's `shown`.
///
/// Its layer passes input through (`LayerPolicy::Pass`): a press outside asks it to close and
/// then lands on what was pressed, except a press on its own trigger, or on the node it hangs
/// from, which is left to that so a second click closes rather than reopens it.
#[component]
pub fn PopoverPopup(
    anchor: Option<Prop<OverlayAnchor>>,
    band: Option<NodeRef>,
    #[prop(default = Placement::BELOW_START)] placement: Prop<Placement>,
    #[prop(default = None)] bounds: Prop<Option<Rect>>,
    #[prop(default = 0.0)] beak: Prop<f32>,
    #[prop(default = SheetWhen::Touched)] sheet: Prop<SheetWhen>,
    #[prop(children)] face: RenderFn<PopupHandle, NodeId>,
) -> NodeId {
    let PopoverRoot {
        open,
        at,
        trigger,
        triggered,
        ..
    } = PopoverRoot::of("PopoverPopup");
    let anchor = anchor.unwrap_or(Prop::Static(OverlayAnchor::Node(trigger)));
    let held = anchor.clone();
    let pressed = create_memo(move || match triggered.any() {
        true => Some(trigger),
        false => held.get().node(),
    });
    let anchor = match band {
        Some(band) => Prop::dynamic(move || match anchor.get() {
            OverlayAnchor::Node(node) => OverlayAnchor::Band { node, band },
            anchor => anchor,
        }),
        None => anchor,
    };
    view! {
        <Anchored
            anchor
            at
            placement
            bounds
            beak
            sheet
            policy=LayerPolicy::Pass
            trigger={pressed}
            open
            face
        />
    }
}

/// What a popover holds, a dialog named by its [`Popover`]'s label.
#[component]
pub fn PopoverPanel(children: Child) -> NodeId {
    let label = PopoverRoot::of("PopoverPanel").label;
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
        <List spacing=0.0>{children}</List>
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
