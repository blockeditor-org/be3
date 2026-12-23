use crate::layer_policy::LayerPolicy;
use crate::layer_stack::Overlay;
use beui_view::types::Dismiss;
use beui_view::types::icons::ICON_ELLIPSIS;
use std::cell::RefCell;
use std::rc::Rc;

use crate as unstyled;
use crate::button::ButtonHandle;
use crate::menu::MenuItem;
use crate::menu_popup::MenuRoot;
use crate::registered::Placed;
use beui_view::primitives::*;
use beui_view::reactive::KeyAt;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::Placement;
use beui_view::types::PointerPress;
use beui_view::types::{Key, KeyPhase};
use beui_view::types::{Pos2, Rect};

/// What the toolbar parts of one `ContextMenu` share, found through context.
#[derive(Clone, Copy)]
struct MenuToolbarRoot {
    at: Memo<Option<Rect>>,
    /// Whether a [`MenuToolbar`] is placed.
    placed: Placed,
    shown: Memo<bool>,
    toolbar: NodeRef,
    /// The face of the toolbar, whose presses are its own.
    bar: NodeRef,
    more: NodeRef,
    on_more: Callback<Pos2>,
    on_close: Callback<()>,
}

impl MenuToolbarRoot {
    fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a `ContextMenu`"))
    }
}

/// The root of a menu that opens over what it builds, on a secondary press (at the pointer)
/// or, with the focus inside it or on the control it belongs to, on Shift+F10 or the Menu key
/// (beneath it); Ctrl or Alt with either is left alone. Among what it
/// builds is a `MenuPopup`, whose keys are its `MenuContent`'s.
///
/// Over a text with a selection it is given `toolbar_at`: where a toolbar is asked for, the
/// [`MenuToolbar`] among what it builds, and written `None` as that closes. A finger held on the
/// text selects then, rather than opening the menu.
#[component]
pub fn ContextMenu(
    #[prop(default = ComponentRef::new())] api: ComponentRef<ContextMenuApi>,
    items: Children<MenuItem>,
    /// Whether what it opens is built, from its opening until its close has finished leaving, for
    /// items that are built only then.
    #[prop(default = create_signal(false))]
    built: Signal<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    toolbar_at: Option<Binding<Option<Rect>>>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let (open, at) = (create_signal(false), create_signal(None));
    let root = MenuRoot::new(items, built, open.into(), at.into_prop());
    let (holder, focusing) = (root.anchor, root.focusing);
    // Only a menu the toolbar's More opened leaves the focus where it was.
    create_effect(move || {
        if !open.get() {
            untrack(|| focusing.set(true));
        }
    });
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
                at.set(None);
                open.set(true);
            }
            true
        },
    );
    let placed = Placed::new();
    let opens_on_hold = toolbar_at.is_none();
    let selected = toolbar_at.unwrap_or(Binding::new(None, Callback::empty()));
    let on_toolbar_close = Callback::new(move |()| selected.set(None));
    let toolbar_at = create_memo(move || selected.get());
    let shown = create_memo(move || {
        placed.any() && toolbar_at.with(Option::is_some) && !open.get() && !disabled.get()
    });
    let toolbar = MenuToolbarRoot {
        at: toolbar_at,
        placed,
        shown,
        toolbar: NodeRef::new(),
        bar: NodeRef::new(),
        more: NodeRef::new(),
        on_more: Callback::new(move |point: Pos2| {
            at.set(Some(point));
            focusing.set(false);
            open.set(true);
            on_toolbar_close.call(());
        }),
        on_close: on_toolbar_close,
    };
    api.fill(ContextMenuApi {
        overlay: root.overlay,
        list: root.list,
        toolbar: toolbar.toolbar,
        more: toolbar.more,
    });
    provide_context(root);
    provide_context(toolbar);
    let press = crate::Press::new().on_secondary_press(move |press: PointerPress| {
        if disabled.get() || (press.touch && !opens_on_hold) {
            return;
        }
        at.set(Some(press.pos));
        open.set(true);
    });
    let content = content.call();
    create_effect(move || {
        if !placed.any() && toolbar_at.with(Option::is_some) {
            on_toolbar_close.call(());
        }
    });
    view! {
        <Interactive
            @node_ref=&holder
            presses={press.presses()}
            on_pointer={press.on_pointer()}
            on_press_outside={move |pos: Pos2| {
                let on_bar = toolbar
                    .bar
                    .try_get()
                    .and_then(|bar| measure(bar).get_untracked())
                    .is_some_and(|bar| bar.rect.contains(pos));
                let on_selection = toolbar_at
                    .get_untracked()
                    .is_some_and(|rect| rect.contains(pos));
                if shown.get_untracked() && !on_bar && !on_selection {
                    on_toolbar_close.call(());
                }
            }}
        >
            {content}
        </Interactive>
    }
}

/// The toolbar of the [`ContextMenu`] it is placed in, over the selection its `toolbar_at` names
/// while the menu is closed. Its face places a [`MenuToolbarItems`] and a [`MenuToolbarMore`].
/// It never takes the focus from what is selected.
#[component]
pub fn MenuToolbar(#[prop(children)] content: BuildFn<NodeId>) -> DynamicSegment<ListItem> {
    let MenuToolbarRoot {
        at,
        placed,
        shown,
        toolbar,
        bar,
        on_close,
        ..
    } = MenuToolbarRoot::of("MenuToolbar");
    placed.add();
    let anchor = create_memo(move || OverlayAnchor::Rect(at.get().unwrap_or(Rect::NOTHING)));
    view! {
        <Show value={shown}>
            <Overlay
                @node_ref=&toolbar
                anchor
                placement=Placement::ABOVE_CENTER
                policy=LayerPolicy::Pass
                contains_focus=false
                open=true
                on_dismiss={move |reason: Dismiss| {
                    if reason != Dismiss::OutsidePress {
                        on_close.call(());
                    }
                }}
                content={move || {
                    let built = content.call();
                    bar.fill(built);
                    built
                }}
            />
        </Show>
    }
}

/// A button for each item of the menu that opens no submenu, in the [`MenuToolbar`] it is
/// placed in.
#[component]
pub fn MenuToolbarItems(
    #[prop(children)] face: RenderFn<ButtonHandle, NodeId>,
) -> DynamicSegment<ListItem> {
    let on_close = MenuToolbarRoot::of("MenuToolbarItems").on_close;
    let shown = store(RefCell::new(Vec::<Rc<MenuItem>>::new()));
    MenuRoot::of("MenuToolbarItems").items.build_each(
        shown,
        |_, item| item,
        move |index| {
            let item = shown.with(|shown| shown.borrow()[index].clone());
            match item.children.get_untracked().is_empty() {
                true => view! {
                    <ToolbarButton item face on_select={on_close} />
                },
                false => view! {
                    <List spacing=0.0 />
                },
            }
        },
    )
}

/// The button of the [`MenuToolbar`] it is placed in that opens the whole menu in its place.
#[component]
pub fn MenuToolbarMore(#[prop(children)] face: Render<ButtonHandle, NodeId>) -> NodeId {
    let MenuToolbarRoot { more, on_more, .. } = MenuToolbarRoot::of("MenuToolbarMore");
    view! {
        <unstyled::Button
            @node_ref=&more
            label="More"
            glyph=ICON_ELLIPSIS
            icon_only=true
            tab_stop=false
            press_focus=false
            on_click_at={move |press: PointerPress| on_more.call(press.pos)}
            face={face}
        />
    }
}

#[component]
fn ToolbarButton(
    item: Rc<MenuItem>,
    face: RenderFn<ButtonHandle, NodeId>,
    on_select: Callback<()>,
) -> NodeId {
    let disabled = item.disabled;
    let action = item.action.clone();
    let clicked = item.on_click;
    view! {
        <unstyled::Button
            label={item.label}
            disabled={item.disabled}
            tab_stop=false
            press_focus=false
            on_click={move || {
                if disabled.get_untracked() {
                    return;
                }
                on_select.call(());
                if let Some(action) = &action {
                    action.run();
                }
                clicked.call(());
            }}
        >|handle: ButtonHandle| {
            face.call(handle)
        }</unstyled::Button>
    }
}

#[derive(Clone, Copy)]
pub struct ContextMenuApi {
    overlay: NodeRef,
    list: NodeRef,
    toolbar: NodeRef,
    more: NodeRef,
}

impl ContextMenuApi {
    pub fn menu(&self) -> NodeId {
        self.list.get()
    }

    pub fn overlay(&self) -> NodeId {
        self.overlay.get()
    }

    /// Whether its menu is built: only from an open until its close has finished leaving.
    pub fn built(&self) -> bool {
        self.overlay.try_get().is_some()
    }

    pub fn open(&self, tree: &impl Inspect) -> bool {
        self.overlay
            .try_get()
            .is_some_and(|overlay| tree.is_overlay_open(overlay))
    }

    pub fn toolbar(&self, tree: &impl Inspect) -> Option<NodeId> {
        self.toolbar
            .try_get()
            .filter(|toolbar| tree.is_overlay_open(*toolbar))
    }

    pub fn more(&self) -> NodeId {
        self.more.get()
    }
}
