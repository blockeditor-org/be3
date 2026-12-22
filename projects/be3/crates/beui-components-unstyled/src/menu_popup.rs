use crate::anchored::{Anchored, PopupHandle, SheetWhen};
use crate::menu::{Level, MenuItem, MenuLevel, MenuThen};
use crate::registered::Registered;
use crate::sheet::SheetGone;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::Placement;
use beui_view::types::{Pos2, Rect};

/// What the parts of one menu share, found through context: its root is a [`Menu`] or a
/// `ContextMenu`.
#[derive(Clone)]
pub(crate) struct MenuRoot {
    pub(crate) items: Run<MenuItem>,
    pub(crate) open: Binding<bool>,
    pub(crate) at: Binding<Option<Pos2>>,
    /// What the popup hangs from: the trigger, or what a context menu opens over.
    pub(crate) anchor: NodeRef,
    /// Whether that is a trigger, whose presses toggle the menu themselves.
    pub(crate) triggered: Registered<()>,
    /// Whether the open menu takes the focus.
    pub(crate) focusing: Signal<bool>,
    pub(crate) overlay: NodeRef,
    pub(crate) list: NodeRef,
}

impl MenuRoot {
    pub(crate) fn new(
        items: Children<MenuItem>,
        open: Binding<bool>,
        at: Binding<Option<Pos2>>,
    ) -> Self {
        Self {
            items: items.into_run(),
            open,
            at,
            anchor: NodeRef::new(),
            triggered: Registered::new(),
            focusing: create_signal(true),
            overlay: NodeRef::new(),
            list: NodeRef::new(),
        }
    }

    pub(crate) fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a menu"))
    }

    /// The menu's own items as a level, whose list has the keyboard while `active`.
    fn level(&self, active: Prop<bool>) -> Level {
        let open = self.open;
        let choose = Callback::new(move |then: MenuThen| {
            if then == MenuThen::Close {
                open.set(false);
            }
        });
        Level::new(self.items.clone(), active, choose)
    }
}

/// The root of a menu of `items`, which lays out nothing itself. Among what it builds are a
/// `MenuTrigger` and a [`MenuPopup`], whose face places a `MenuPanel`; or, for a menu laid out in
/// place, the `MenuPanel` itself, which has the keyboard while `open`.
///
/// Opened `at` a point, the popup lies there rather than beside the trigger. Choosing an item
/// closes every level (unless its `MenuThen` says otherwise), as a press outside does.
#[component]
pub fn Menu(
    items: Children<MenuItem>,
    #[prop(default = false)] open: Binding<bool>,
    #[prop(default = None)] at: Binding<Option<Pos2>>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let root = MenuRoot::new(items, open, at);
    provide_context(root.level(open.into_prop()));
    provide_context(root);
    content.call()
}

/// What the menu it is placed in opens, as `Anchored` places it beside `anchor` (without one, the
/// trigger, or what a context menu opens over). Its face frames a `MenuPanel`, in a sheet where
/// the handle says so. It is built when the menu opens and dropped once its close has finished
/// leaving, so a closed menu costs nothing.
#[component]
pub fn MenuPopup(
    anchor: Option<Prop<OverlayAnchor>>,
    /// `Placement::BELOW_START` for a menu that must keep clear of what it opened from, such as a
    /// bar or its grip.
    #[prop(default = Placement::Menu)]
    placement: Prop<Placement>,
    #[prop(default = None)] bounds: Prop<Option<Rect>>,
    #[prop(default = SheetWhen::Touched)] sheet: Prop<SheetWhen>,
    /// Filled with the popup's overlay while the menu is built.
    overlay: Option<NodeRef>,
    #[prop(children)] face: RenderFn<PopupHandle, NodeId>,
) -> DynamicSegment<ListItem> {
    let root = MenuRoot::of("MenuPopup");
    let MenuRoot {
        open,
        at,
        triggered,
        focusing,
        ..
    } = root;
    let overlay = overlay.unwrap_or(root.overlay);
    let anchor = anchor.unwrap_or(Prop::Static(OverlayAnchor::Node(root.anchor)));
    let trigger = create_memo(move || triggered.any().then_some(root.anchor));
    let built = create_signal(false);
    create_effect(move || {
        if open.get() {
            untrack(|| built.set(true));
        }
    });
    let gone = Callback::new(move |()| {
        if built.is_alive() && !open.get_untracked() {
            built.set(false);
        }
    });
    view! {
        <Show value={built}>|| {
            let (root, anchor) = (root.clone(), anchor.clone());
            let (placement, bounds, sheet) = (placement.clone(), bounds.clone(), sheet.clone());
            let level_bounds = bounds.clone();
            view! {
                <Anchored
                    anchor={anchor}
                    at
                    placement
                    bounds
                    open
                    sheet
                    contains_focus={focusing}
                    trigger={trigger}
                    overlay
                >|popup: PopupHandle| {
                    match popup.sheet {
                        true => provide_context(SheetGone(gone)),
                        false => on_cleanup(move || gone.call(())),
                    }
                    let mut level =
                        root.level(Prop::dynamic(move || popup.shown.get() && focusing.get()));
                    level.bounds = level_bounds.clone();
                    level.list = root.list;
                    view! {
                        <MenuLevel level face={move || face.call(popup)} />
                    }
                }</Anchored>
            }
        }</Show>
    }
}
