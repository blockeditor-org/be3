use crate::anchored::{Anchored, PopupArea, PopupHandle, SheetWhen};
use crate::button::Trigger;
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

/// What the parts of one menu share, found through context: its root is a [`Menu`] or a
/// `ContextMenu`.
#[derive(Clone)]
pub(crate) struct MenuRoot {
    pub(crate) items: Run<MenuItem>,
    /// Whether what it opens is built.
    built: Signal<bool>,
    pub(crate) open: Binding<bool>,
    at: Prop<Option<Pos2>>,
    /// Where a `ContextMenu` opens, which any button among what it opens over may say.
    from: Option<Signal<OpenedFrom>>,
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
        at: Prop<Option<Pos2>>,
    ) -> Self {
        Self {
            items: items.into_run(),
            built,
            open,
            at,
            from: None,
            anchor: NodeRef::new(),
            triggered: Placed::new(),
            focusing: create_signal(true),
            overlay: NodeRef::new(),
            list: NodeRef::new(),
        }
    }

    /// The root of a `ContextMenu` opening `from` where it says.
    pub(crate) fn over(
        items: Children<MenuItem>,
        built: Signal<bool>,
        open: Signal<bool>,
        from: Signal<OpenedFrom>,
    ) -> Self {
        Self {
            from: Some(from),
            ..Self::new(
                items,
                built,
                open.into(),
                Prop::dynamic(move || from.get().at()),
            )
        }
    }

    pub(crate) fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a menu"))
    }

    pub(crate) fn trigger(&self) -> Trigger {
        if let Some(from) = self.from {
            let (open, node) = (self.open, NodeRef::new());
            let here = OpenedFrom::Button(node);
            let shown = create_memo(move || open.get() && from.get() == here);
            let toggle = move |now: bool| {
                from.set(here);
                open.set(now);
            };
            return Trigger {
                open: Binding::new(shown, toggle),
                node,
            };
        }
        self.triggered.add();
        Trigger {
            open: self.open,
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
    let root = MenuRoot::new(items, built, open, at);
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
        at,
        triggered,
        focusing,
        built,
        from,
        ..
    } = root.clone();
    let overlay = overlay.unwrap_or(root.overlay);
    let button = move || from.and_then(|from| from.get().button());
    let anchor = anchor.unwrap_or_else(|| match from {
        Some(_) => Prop::dynamic(move || OverlayAnchor::Node(button().unwrap_or(root.anchor))),
        None => Prop::Static(OverlayAnchor::Node(root.anchor)),
    });
    let trigger = move || button().or_else(|| triggered.any().then_some(root.anchor));
    let placement = placement.unwrap_or_else(|| {
        use_context::<PopupArea>().map_or(Prop::Static(Placement::Menu), |place| {
            place.placement.into_prop()
        })
    });
    view! {
        <Anchored
            anchor
            at
            placement
            open
            built
            sheet
            contains_focus={focusing}
            trigger={trigger}
            overlay
        >|popup: PopupHandle| {
            let mut level =
                root.level(Prop::dynamic(move || popup.open.get() && focusing.get()));
            level.list = root.list;
            view! {
                <MenuLevel level content={move || face.call(popup)} />
            }
        }</Anchored>
    }
}
