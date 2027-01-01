use crate::anchored::{AnchoredLayer, PopupArea, PopupHandle, SheetWhen, build_as_it_opens};
use crate::button::Trigger;
use crate::layer_policy::LayerPolicy;
use crate::menu::{Level, MenuItem, MenuLevel, MenuThen};
use crate::registered::Placed;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::Pos2;
use beui_view::types::{Key, KeyPhase, Placement};

/// Where a `ContextMenu` opens.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum OpenedFrom {
    /// Beneath what it opens over.
    Keys,
    Press(Pos2),
    /// At a button among what it opens over.
    Button(NodeRef),
}

impl OpenedFrom {
    fn at(self) -> Option<Pos2> {
        match self {
            OpenedFrom::Press(at) => Some(at),
            OpenedFrom::Keys | OpenedFrom::Button(_) => None,
        }
    }

    fn button(self) -> Option<NodeRef> {
        match self {
            OpenedFrom::Button(button) => Some(button),
            OpenedFrom::Keys | OpenedFrom::Press(_) => None,
        }
    }
}

/// What says where a menu opens.
#[derive(Clone)]
pub(crate) enum Origin {
    /// At a point, or else beside its trigger.
    Trigger(Prop<Option<Pos2>>),
    /// A `ContextMenu`'s, which any button among what it opens over may set.
    Over(Signal<OpenedFrom>),
}

/// What the parts of one menu share, found through context: its root is a [`Menu`] or a
/// `ContextMenu`.
#[derive(Clone)]
pub(crate) struct MenuRoot {
    pub(crate) items: Run<MenuItem>,
    /// Whether what it opens is built.
    built: Signal<bool>,
    pub(crate) open: Binding<bool>,
    /// Whether it is open as a sheet, rather than beside what opened it.
    raised: Signal<bool>,
    pub(crate) origin: Origin,
    /// What the popup hangs from: the trigger, or what a context menu opens over.
    pub(crate) anchor: NodeRef,
    /// Whether that is a trigger, whose presses toggle the menu themselves.
    triggered: Placed,
    /// Whether the open menu takes the focus.
    pub(crate) focusing: Signal<bool>,
    pub(crate) overlay: NodeRef,
    pub(crate) list: NodeRef,
}

impl MenuRoot {
    pub(crate) fn new(
        items: Children<MenuItem>,
        built: Signal<bool>,
        open: Binding<bool>,
        origin: Origin,
    ) -> Self {
        Self {
            items: items.into_run(),
            built,
            open,
            raised: create_signal(false),
            origin,
            anchor: NodeRef::new(),
            triggered: Placed::new(),
            focusing: create_signal(true),
            overlay: NodeRef::new(),
            list: NodeRef::new(),
        }
    }

    pub(crate) fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a menu"))
    }

    pub(crate) fn trigger(&self) -> Trigger {
        let (open, raised) = (self.open, self.raised);
        if let Origin::Over(from) = self.origin {
            let node = NodeRef::new();
            let here = OpenedFrom::Button(node);
            let shown = create_memo(move || open.get() && from.get() == here);
            let toggle = move |now: bool| {
                from.set(here);
                open.set(now);
            };
            return Trigger {
                open: Binding::new(shown, toggle),
                dropped: create_memo(move || shown.get() && !raised.get()),
                node,
            };
        }
        self.triggered.add();
        Trigger {
            open,
            dropped: create_memo(move || open.get() && !raised.get()),
            node: self.anchor,
        }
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

/// Runs `open` on Shift+F10 or the Menu key with the focus on `holder`, inside it or on the
/// control it belongs to; Ctrl or Alt with either is left alone.
pub(crate) fn on_menu_key(holder: NodeRef, disabled: Prop<bool>, open: impl Fn() + 'static) {
    on_key(
        KeyAt::Control(holder),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            let Some(press) = event.press() else {
                return false;
            };
            let held = press.modifiers;
            let menu_key = match press.key {
                Key::F10 => held.shift && !held.ctrl && !held.alt,
                Key::ContextMenu => !held.ctrl && !held.alt,
                _ => false,
            };
            if !menu_key || event.target.node.is_none() || disabled.get_untracked() {
                return false;
            }
            if press.pressed {
                open();
            }
            true
        },
    );
}

/// The root of a menu of `items`, which lays out nothing itself. Among what it builds are a
/// `Button` that `opens` it and a [`MenuPopup`], whose face places a `MenuContent`; or, for a menu laid out in
/// place, the `MenuContent` itself, which has the keyboard while `open`.
///
/// Opened `at` a point, the popup lies there rather than beside the trigger. Choosing an item
/// closes every level (unless its `MenuThen` says otherwise), as a press outside does.
#[component]
pub fn Menu(
    items: Children<MenuItem>,
    /// Whether what it opens is built, from its opening until its close has finished leaving, for
    /// items that are built only then.
    #[prop(default = create_signal(false))]
    built: Signal<bool>,
    #[prop(default = false)] open: Binding<bool>,
    #[prop(default = None)] at: Prop<Option<Pos2>>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let root = MenuRoot::new(items, built, open, Origin::Trigger(at));
    provide_context(root.level(open.into_prop()));
    provide_context(root);
    content.call()
}

/// What the menu it is placed in opens, as `Anchored` places it beside `anchor` (without one, the
/// trigger, or what a context menu opens over). Its face frames a `MenuContent`, in a sheet where
/// the handle says so.
#[component]
pub fn MenuPopup(
    anchor: Option<Prop<OverlayAnchor>>,
    /// Over what it opened from, unless given: in a `PopupArea` (a bar's) where that says.
    placement: Option<Prop<Placement>>,
    #[prop(default = SheetWhen::Touched)] sheet: Prop<SheetWhen>,
    /// Filled with the popup's overlay while the menu is built.
    overlay: Option<NodeRef>,
    #[prop(children)] face: RenderFn<PopupHandle, NodeId>,
) -> DynamicSegment<ListItem> {
    let root = MenuRoot::of("MenuPopup");
    let MenuRoot {
        open,
        origin,
        triggered,
        focusing,
        built,
        raised,
        ..
    } = root.clone();
    let overlay = overlay.unwrap_or(root.overlay);
    let (at, from) = match origin {
        Origin::Trigger(at) => (at, None),
        Origin::Over(from) => (Prop::dynamic(move || from.get().at()), Some(from)),
    };
    let button = move || from.and_then(|from| from.get().button());
    let anchor = anchor.unwrap_or_else(|| {
        Prop::dynamic(move || OverlayAnchor::Node(button().unwrap_or(root.anchor)))
    });
    let trigger = move || button().or_else(|| triggered.any().then_some(root.anchor));
    let placement = placement.unwrap_or_else(|| {
        use_context::<PopupArea>().map_or(Prop::Static(Placement::MENU), |place| {
            place.placement.into_prop()
        })
    });
    let trigger = Prop::dynamic(trigger);
    let face = RenderFn::new(move |popup: PopupHandle| {
        let mut level = root.level(Prop::dynamic(move || popup.open.get() && focusing.get()));
        level.list = root.list;
        view! {
            <MenuLevel level content={move || face.call(popup)} />
        }
    });
    build_as_it_opens(open, built);
    view! {
        <Show value={built}>||
            <AnchoredLayer
                anchor={anchor.clone()}
                at={at.clone()}
                placement={placement.clone()}
                beak=false
                open
                built
                sheet={sheet.clone()}
                contains_focus={focusing}
                policy=LayerPolicy::BlocksAll
                trigger={trigger.clone()}
                overlay
                raised
                face
            />
        </Show>
    }
}
